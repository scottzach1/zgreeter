//! The states of a login. Keys and greetd's responses go in, and effects come out.
//!
//! greetd alone decides whether the password was right. This only passes answers on.

use crate::{
    config::Config,
    layout,
    message::{ErrorType, Question, Request, Response},
    secret::Secret,
    view::{BoxState, Content, Power, View},
};

/// How long the first press of F1, F2 or F3 counts.
const POWER_MILLIS: u64 = 5000;
/// In letters. More would not fit into the box.
const LONGEST_PROMPT: usize = 40;
/// In letters, as in useradd.
const LONGEST_NAME: usize = 32;
/// How long it waits for a name. It is shown, so nobody should find the screen like that and
/// type a password.
const NAMING_MILLIS: u64 = 30_000;
/// How long a trial says that it worked.
const WORKED_MILLIS: u64 = 3000;
/// Of what PAM says in one try. More would not fit on the screen.
const LONGEST_MESSAGE: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Backspace,
    Clear,
    Enter,
    /// Asks for the name of another user, or goes back to the usual one.
    OtherUser,
    Power(Power),
}

pub enum Event {
    Key(Key),
    CapsLock(bool),
    Response(Response),
    /// Restarting or shutting down did not work.
    PowerFailed,
    Tick,
}

pub enum Effect {
    Send(Request),
    /// The session starts once zgreeter is gone. In a trial, there is none.
    Finish,
    Power(Power),
}

enum State {
    /// Waits until greetd has dropped the login before.
    Cancelling,
    /// Waits for PAM.
    Checking,
    /// Waits for the user.
    Asking { secret: bool, prompt: String },
    /// Failed before anything was asked. Trying again at once could go on forever.
    Stuck,
    /// Waits for the name of another user.
    Naming { until: u64 },
    /// Waits until greetd has the command of the session.
    Launching,
    /// A trial, and the password was right.
    Worked { until: u64 },
}

pub struct Login {
    /// From the config.
    usual_user: String,
    user: String,
    /// Another user, while it is typed.
    name: String,
    trial: bool,
    command: String,
    environment: Vec<String>,
    state: State,
    typed: Secret,
    /// How many letters the last secret had, to show them while it is checked.
    sent: usize,
    /// Whether the user has answered anything in this try.
    answered: bool,
    /// Why the last try failed, until something is typed.
    failure: Option<&'static str>,
    message: String,
    caps_lock: bool,
    power: Option<(Power, u64)>,
}

impl Login {
    /// The first request is to cancel, because a greeter that crashed can have left a login
    /// behind. A trial never starts a session.
    #[must_use]
    pub fn new(config: &Config, trial: bool) -> (Self, Vec<Effect>) {
        let login = Self {
            usual_user: config.user.clone(),
            user: config.user.clone(),
            name: String::new(),
            trial,
            command: config.session.clone(),
            environment: config.environment.clone(),
            state: State::Cancelling,
            typed: Secret::default(),
            sent: 0,
            answered: true,
            failure: None,
            message: String::new(),
            caps_lock: false,
            power: None,
        };
        (login, vec![Effect::Send(Request::CancelSession)])
    }

    /// `now` is in milliseconds, from any start.
    pub fn handle(&mut self, event: Event, now: u64) -> Vec<Effect> {
        if self.power.is_some_and(|(_, until)| now >= until) {
            self.power = None;
        }
        match event {
            Event::Key(Key::Power(power)) => {
                if self.power.take().is_some_and(|(first, _)| first == power) {
                    return vec![Effect::Power(power)];
                }
                self.power = Some((power, now + POWER_MILLIS));
                vec![]
            }
            Event::Key(key) => {
                self.power = None;
                self.key(key, now)
            }
            Event::CapsLock(on) => {
                self.caps_lock = on;
                vec![]
            }
            Event::Response(response) => self.response(response, now),
            Event::PowerFailed => {
                self.message.clear();
                self.say("That did not work. See the journal.");
                vec![]
            }
            Event::Tick => match self.state {
                State::Worked { until } if now >= until => vec![Effect::Finish],
                State::Naming { until } if now >= until => self.naming(Key::OtherUser, now),
                _ => vec![],
            },
        }
    }

    /// When it wants a `Tick`.
    #[must_use]
    pub fn deadline(&self) -> Option<u64> {
        let state = match self.state {
            State::Worked { until } | State::Naming { until } => Some(until),
            _ => None,
        };
        let power = self.power.map(|(_, until)| until);
        power.into_iter().chain(state).min()
    }

    fn key(&mut self, key: Key, now: u64) -> Vec<Effect> {
        match (&self.state, key) {
            (State::Naming { .. }, _) => return self.naming(key, now),
            (State::Asking { .. } | State::Stuck, Key::OtherUser) => {
                self.typed.clear();
                self.name.clear();
                self.failure = None;
                self.message = format!("Escape leads back to {}", self.usual_user);
                let until = now + NAMING_MILLIS;
                self.state = State::Naming { until };
                return vec![];
            }
            (State::Stuck, Key::Enter) => return self.create(),
            _ => {}
        }
        let State::Asking { secret, prompt } = &self.state else {
            return vec![];
        };
        match key {
            Key::Letter(letter) => {
                self.failure = None;
                self.typed.push(letter);
            }
            Key::Backspace => self.typed.pop(),
            Key::Clear => self.typed.clear(),
            // An empty password is a mistake, and could lock the account.
            Key::Enter if *secret && self.typed.is_empty() && is_password(prompt) => {}
            Key::Enter => {
                self.sent = if *secret { self.typed.letters() } else { 0 };
                self.answered = true;
                self.failure = None;
                self.message.clear();
                self.state = State::Checking;
                let answer = std::mem::take(&mut self.typed);
                return vec![Effect::Send(Request::Answer(Some(answer)))];
            }
            Key::OtherUser | Key::Power(_) => {}
        }
        vec![]
    }

    fn naming(&mut self, key: Key, now: u64) -> Vec<Effect> {
        let until = now + NAMING_MILLIS;
        self.state = State::Naming { until };
        match key {
            Key::Letter(letter) => {
                let fits = self.name.chars().count() < LONGEST_NAME;
                if fits && layout::is_plain(letter) && !letter.is_whitespace() {
                    self.name.push(letter);
                }
                return vec![];
            }
            Key::Backspace => {
                self.name.pop();
                return vec![];
            }
            Key::Clear if !self.name.is_empty() => {
                self.name.clear();
                return vec![];
            }
            Key::Enter if !self.name.is_empty() => self.user = std::mem::take(&mut self.name),
            Key::Enter | Key::Clear | Key::OtherUser => self.user.clone_from(&self.usual_user),
            Key::Power(_) => return vec![],
        }
        // greetd still has the login of the user before.
        self.name.clear();
        self.message.clear();
        self.sent = 0;
        self.answered = true;
        self.state = State::Cancelling;
        vec![Effect::Send(Request::CancelSession)]
    }

    fn response(&mut self, response: Response, now: u64) -> Vec<Effect> {
        match (&self.state, response) {
            // greetd forgets the login even if it reports an error here.
            (State::Cancelling, _) => {
                if self.answered {
                    return self.create();
                }
                self.state = State::Stuck;
                vec![]
            }
            (State::Checking, Response::Success) if self.trial => {
                let until = now + WORKED_MILLIS;
                self.state = State::Worked { until };
                vec![Effect::Send(Request::CancelSession)]
            }
            (State::Checking, Response::Success) => {
                self.state = State::Launching;
                vec![Effect::Send(Request::StartSession {
                    command: self.command.clone(),
                    environment: self.environment.clone(),
                })]
            }
            (
                State::Checking,
                Response::AuthMessage {
                    auth_message_type,
                    auth_message,
                },
            ) => {
                let secret = match auth_message_type {
                    Question::Secret => true,
                    Question::Visible => false,
                    Question::Info | Question::Error => {
                        self.say(&auth_message);
                        return vec![Effect::Send(Request::Answer(None))];
                    }
                };
                self.state = State::Asking {
                    secret,
                    prompt: plain(&auth_message),
                };
                vec![]
            }
            (
                State::Checking | State::Launching,
                Response::Error {
                    error_type,
                    description,
                },
            ) => {
                self.failure = Some(match error_type {
                    ErrorType::AuthError if self.sent > 0 => "Wrong password",
                    ErrorType::AuthError => "Login failed",
                    ErrorType::Error => {
                        self.say(&description);
                        "Login failed"
                    }
                });
                self.state = State::Cancelling;
                vec![Effect::Send(Request::CancelSession)]
            }
            (State::Launching, Response::Success) => vec![Effect::Finish],
            // It only agrees that the login is cancelled.
            (State::Worked { .. }, _) => vec![],
            // greetd only speaks when asked, so these cannot happen.
            (State::Launching, Response::AuthMessage { .. })
            | (State::Asking { .. } | State::Naming { .. } | State::Stuck, _) => vec![],
        }
    }

    fn create(&mut self) -> Vec<Effect> {
        self.answered = false;
        self.sent = 0;
        self.state = State::Checking;
        let user = self.user.clone();
        vec![Effect::Send(Request::CreateSession { user })]
    }

    /// PAM says some things twice, once for each try.
    fn say(&mut self, text: &str) {
        let text = text.trim();
        if self.message.contains(text) || self.message.len() + text.len() > LONGEST_MESSAGE {
            return;
        }
        if !self.message.is_empty() {
            self.message.push('\n');
        }
        self.message.push_str(text);
    }

    #[must_use]
    pub fn view(&self) -> View<'_> {
        let failed = self.failure.unwrap_or_default();
        let (state, content) = match &self.state {
            State::Asking { secret, prompt } => {
                let content = if self.typed.is_empty() {
                    Content::Prompt(match self.failure {
                        Some(failure) => failure,
                        None if is_password(prompt) => "Password...",
                        None => prompt,
                    })
                } else if *secret {
                    Content::Dots(self.typed.letters())
                } else {
                    Content::Text(self.typed.as_str())
                };
                (BoxState::Ready, content)
            }
            State::Stuck => (
                BoxState::Failed,
                Content::Prompt("Press Enter to try again"),
            ),
            State::Naming { .. } if self.name.is_empty() => {
                (BoxState::Ready, Content::Prompt("User name"))
            }
            State::Naming { .. } => (BoxState::Ready, Content::Text(&self.name)),
            State::Worked { .. } => (BoxState::Checking, Content::Prompt("The login works")),
            // The start, and the moment between a wrong password and the next question.
            _ if self.sent == 0 => (BoxState::Ready, Content::Prompt(failed)),
            _ if self.failure.is_some() => (BoxState::Failed, Content::Prompt(failed)),
            _ => (BoxState::Checking, Content::Dots(self.sent)),
        };
        let user = if matches!(self.state, State::Naming { .. }) {
            "Other user"
        } else {
            &self.user
        };
        View {
            user,
            has_picture: user == self.usual_user,
            state: if self.failure.is_some() {
                BoxState::Failed
            } else {
                state
            },
            content,
            message: if self.message.is_empty() && self.caps_lock {
                "Caps Lock is on"
            } else {
                &self.message
            },
            power: self.power.map(|(power, _)| power),
        }
    }
}

/// Short, and without control characters.
fn plain(prompt: &str) -> String {
    let letters = prompt.trim().chars().filter(|&c| layout::is_plain(c));
    letters.take(LONGEST_PROMPT).collect()
}

/// The usual question. Any other is shown as PAM wrote it.
fn is_password(prompt: &str) -> bool {
    prompt
        .trim()
        .trim_end_matches(':')
        .eq_ignore_ascii_case("password")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Test {
        login: Login,
        now: u64,
    }

    fn ask(kind: Question, text: &str) -> Response {
        Response::AuthMessage {
            auth_message_type: kind,
            auth_message: text.into(),
        }
    }

    fn password() -> Response {
        ask(Question::Secret, "Password: ")
    }

    fn error(error_type: ErrorType) -> Response {
        Response::Error {
            error_type,
            description: "pam says no".into(),
        }
    }

    impl Test {
        fn new() -> Self {
            let config = Config::parse("user = \"me\"\nsession = \"sway\"").unwrap();
            let (login, effects) = Login::new(&config, false);
            assert_eq!(names(&effects), ["cancel"]);
            Self { login, now: 0 }
        }

        /// Types the name of another user.
        fn other(&mut self, name: &str) -> Vec<String> {
            assert!(self.key(Key::OtherUser).is_empty());
            self.typed(name)
        }

        /// Asked for the password.
        fn asking() -> Self {
            let mut test = Self::new();
            assert_eq!(test.greetd(Response::Success), ["create me"]);
            assert!(test.greetd(password()).is_empty());
            test
        }

        fn event(&mut self, event: Event) -> Vec<String> {
            names(&self.login.handle(event, self.now))
        }

        fn greetd(&mut self, response: Response) -> Vec<String> {
            self.event(Event::Response(response))
        }

        fn key(&mut self, key: Key) -> Vec<String> {
            self.event(Event::Key(key))
        }

        fn typed(&mut self, text: &str) -> Vec<String> {
            for letter in text.chars() {
                assert!(self.key(Key::Letter(letter)).is_empty());
            }
            self.key(Key::Enter)
        }
    }

    fn names(effects: &[Effect]) -> Vec<String> {
        let name = |effect: &Effect| match effect {
            Effect::Finish => "finish".into(),
            Effect::Power(power) => format!("{power:?}"),
            Effect::Send(Request::CancelSession) => "cancel".into(),
            Effect::Send(Request::CreateSession { user }) => format!("create {user}"),
            Effect::Send(Request::StartSession { command, .. }) => format!("start {command}"),
            Effect::Send(Request::Answer(None)) => "confirm".into(),
            Effect::Send(Request::Answer(Some(secret))) => format!("answer {}", secret.as_str()),
        };
        effects.iter().map(name).collect()
    }

    #[test]
    fn logs_in() {
        let mut test = Test::asking();
        assert_eq!(test.login.view().content, Content::Prompt("Password..."));
        assert_eq!(test.typed("hunter2"), ["answer hunter2"]);
        assert!(test.login.typed.is_empty(), "nothing of it is left");
        let view = test.login.view();
        assert_eq!(
            (view.state, view.content),
            (BoxState::Checking, Content::Dots(7))
        );
        assert_eq!(test.greetd(Response::Success), ["start sway"]);
        assert_eq!(test.greetd(Response::Success), ["finish"]);
    }

    #[test]
    fn a_wrong_password_allows_another_try() {
        let mut test = Test::asking();
        for _ in 0..3 {
            assert_eq!(test.typed("wrong"), ["answer wrong"]);
            assert_eq!(test.greetd(error(ErrorType::AuthError)), ["cancel"]);
            assert_eq!(test.login.view().state, BoxState::Failed);
            assert_eq!(test.greetd(Response::Success), ["create me"]);
            assert_eq!(test.login.view().state, BoxState::Failed);
            assert!(test.greetd(password()).is_empty());
            let view = test.login.view();
            assert_eq!(view.state, BoxState::Failed);
            assert_eq!(view.content, Content::Prompt("Wrong password"));
            test.key(Key::Letter('x'));
            assert_eq!(test.login.view().state, BoxState::Ready);
            test.key(Key::Clear);
        }
    }

    #[test]
    fn a_locked_account_does_not_loop() {
        let mut test = Test::new();
        test.greetd(Response::Success);
        assert_eq!(test.greetd(ask(Question::Info, "Locked.")), ["confirm"]);
        assert_eq!(test.greetd(error(ErrorType::AuthError)), ["cancel"]);
        assert!(test.greetd(Response::Success).is_empty());
        let view = test.login.view();
        assert_eq!(view.content, Content::Prompt("Press Enter to try again"));
        assert_eq!(view.message, "Locked.");
        assert!(test.key(Key::Letter('x')).is_empty());
        assert_eq!(test.key(Key::Enter), ["create me"]);
    }

    #[test]
    fn answers_other_questions() {
        let mut test = Test::asking();
        test.typed("old");
        assert_eq!(test.greetd(ask(Question::Error, "It expired")), ["confirm"]);
        assert!(
            test.greetd(ask(Question::Secret, "New password: "))
                .is_empty()
        );
        let view = test.login.view();
        assert_eq!(view.content, Content::Prompt("New password:"));
        assert_eq!(view.message, "It expired");
        assert_eq!(test.typed("new"), ["answer new"]);
        test.greetd(ask(Question::Visible, "Code:"));
        test.key(Key::Letter('1'));
        assert_eq!(test.login.view().content, Content::Text("1"));
        assert_eq!(test.key(Key::Enter), ["answer 1"]);
        // PAM can wait for Enter alone.
        test.greetd(ask(Question::Secret, "Press Enter"));
        assert_eq!(test.key(Key::Enter), ["answer "]);
    }

    #[test]
    fn keys_only_count_while_it_asks() {
        let mut test = Test::asking();
        assert!(test.key(Key::Enter).is_empty(), "nothing typed yet");
        test.typed("a");
        assert!(test.typed("bc").is_empty());
        test.greetd(error(ErrorType::AuthError));
        test.greetd(Response::Success);
        test.greetd(password());
        assert!(test.login.typed.is_empty());
    }

    #[test]
    fn a_session_that_does_not_start_is_a_failure() {
        let mut test = Test::asking();
        test.typed("a");
        test.greetd(Response::Success);
        assert_eq!(test.greetd(error(ErrorType::Error)), ["cancel"]);
        assert_eq!(test.login.view().message, "pam says no");
    }

    #[test]
    fn nothing_starts_unless_greetd_agrees() {
        // Every order of four responses, with a key pressed in between. `start` may only
        // follow a success that answers a question to PAM, and `finish` a success after that.
        let responses = [
            Response::Success,
            password(),
            ask(Question::Info, "x"),
            error(ErrorType::AuthError),
            error(ErrorType::Error),
        ];
        for order in 0..responses.len().pow(4) {
            let mut test = Test::new();
            let mut last = vec!["cancel".to_owned()];
            let mut started = false;
            for step in 0..4 {
                let response =
                    responses[order / responses.len().pow(step) % responses.len()].clone();
                let success = response == Response::Success;
                let effects = test.greetd(response);
                if effects.iter().any(|effect| effect.starts_with("start")) {
                    let was_pam = |e: &String| {
                        e.starts_with("create") || e == "confirm" || e.starts_with("answer")
                    };
                    assert!(success && last.iter().any(was_pam), "{order}");
                    started = true;
                }
                if effects.contains(&"finish".into()) {
                    assert!(success && started, "{order}");
                    break;
                }
                last = effects;
                last.extend(test.typed("a"));
            }
        }
    }

    #[test]
    fn restarting_takes_two_presses() {
        let mut test = Test::asking();
        let restart = Key::Power(Power::Restart);
        let shut_down = Key::Power(Power::ShutDown);
        assert!(test.key(restart).is_empty());
        assert_eq!(test.login.view().power, Some(Power::Restart));
        assert_eq!(test.key(restart), ["Restart"]);

        assert!(test.key(restart).is_empty());
        assert!(test.key(shut_down).is_empty(), "another key");
        assert!(test.key(Key::Letter('a')).is_empty());
        assert!(test.key(shut_down).is_empty(), "something in between");
        test.now = test.login.deadline().unwrap();
        test.event(Event::Tick);
        assert_eq!(test.login.view().power, None);
        assert!(test.key(shut_down).is_empty(), "too late");
        assert_eq!(test.key(shut_down), ["ShutDown"]);
    }

    #[test]
    fn another_user_can_log_in() {
        let mut test = Test::asking();
        test.key(Key::Letter('x'));
        assert_eq!(test.other("you"), ["cancel"]);
        assert!(test.login.typed.is_empty(), "nothing of the first password");
        assert_eq!(test.greetd(Response::Success), ["create you"]);
        test.greetd(password());
        let view = test.login.view();
        assert_eq!((view.user, view.has_picture), ("you", false));
        assert_eq!(view.content, Content::Prompt("Password..."));

        // A wrong password stays with this user.
        test.typed("a");
        test.greetd(error(ErrorType::AuthError));
        assert_eq!(test.greetd(Response::Success), ["create you"]);
        test.greetd(password());

        // Nothing typed, Escape and F4 lead back.
        for key in [Key::Enter, Key::Clear, Key::OtherUser] {
            test.key(Key::OtherUser);
            assert_eq!(test.login.view().user, "Other user");
            assert_eq!(test.key(key), ["cancel"]);
            assert_eq!(test.greetd(Response::Success), ["create me"]);
            test.greetd(password());
            assert!(test.login.view().has_picture);
        }
    }

    #[test]
    fn another_user_only_while_it_asks() {
        let mut test = Test::asking();
        test.typed("a");
        assert!(test.key(Key::OtherUser).is_empty());
        assert_eq!(test.login.view().user, "me");
        test.greetd(error(ErrorType::AuthError));
        test.greetd(Response::Success);
        test.greetd(error(ErrorType::AuthError));
        test.greetd(Response::Success);
        assert_eq!(test.other("you"), ["cancel"], "also when it is stuck");

        let mut test = Test::asking();
        test.key(Key::OtherUser);
        for letter in "a b\u{202e}".chars().chain(['c'; 100]) {
            test.key(Key::Letter(letter));
        }
        assert!(test.login.name.starts_with("abc"));
        assert_eq!(test.login.name.len(), LONGEST_NAME);
        test.now += NAMING_MILLIS - 1;
        assert!(test.event(Event::Tick).is_empty());
        assert!(test.key(Key::Backspace).is_empty());
        test.now += NAMING_MILLIS - 1;
        assert!(test.event(Event::Tick).is_empty(), "a key starts it again");
        test.now += 1;
        assert_eq!(test.event(Event::Tick), ["cancel"], "back by itself");
        assert_eq!(test.greetd(Response::Success), ["create me"]);
        test.greetd(password());

        test.key(Key::OtherUser);
        test.key(Key::Letter('a'));
        assert!(test.key(Key::Clear).is_empty(), "first it only clears");
        assert_eq!(test.key(Key::Clear), ["cancel"]);
    }

    #[test]
    fn a_trial_starts_nothing_and_ends() {
        let mut test = Test::asking();
        test.login.trial = true;
        test.typed("a");
        assert_eq!(test.greetd(Response::Success), ["cancel"]);
        assert!(test.greetd(Response::Success).is_empty());
        assert_eq!(
            test.login.view().content,
            Content::Prompt("The login works")
        );
        assert!(test.event(Event::Tick).is_empty(), "too early to read it");
        test.now = test.login.deadline().unwrap();
        assert_eq!(test.event(Event::Tick), ["finish"]);
    }

    #[test]
    fn a_strange_question_stays_in_the_box() {
        let mut test = Test::asking();
        test.typed("a");
        let question = format!("a\u{1b}[0m\u{202e}b\n{}", "x".repeat(60_000));
        test.greetd(ask(Question::Visible, &question));
        let Content::Prompt(prompt) = test.login.view().content else {
            panic!("no prompt");
        };
        assert!(prompt.starts_with("a[0mbxx"));
        assert_eq!(prompt.len(), LONGEST_PROMPT);
    }

    #[test]
    fn messages_do_not_pile_up() {
        let mut test = Test::asking();
        test.event(Event::CapsLock(true));
        assert_eq!(test.login.view().message, "Caps Lock is on");
        test.typed("a");
        for _ in 0..100 {
            test.greetd(ask(Question::Info, "same"));
            test.greetd(ask(Question::Info, &"long ".repeat(100)));
        }
        assert!(test.login.message.len() < LONGEST_MESSAGE);
        test.greetd(password());
        test.typed("b");
        assert!(test.login.message.is_empty());
    }
}
