//! What the login screen shows. This is all that the drawing code gets to know, so it can
//! see how long a password is, but not the password.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxState {
    #[default]
    Ready,
    Checking,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content<'a> {
    /// In italics, while nothing has been typed.
    Prompt(&'a str),
    /// One for each letter of a secret.
    Dots(usize),
    /// What was typed, if it is not a secret.
    Text(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Restart,
    ShutDown,
    /// Give up, so that tuigreet takes over.
    TextLogin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View<'a> {
    pub user: &'a str,
    /// Whether the picture belongs to this user.
    pub has_picture: bool,
    pub state: BoxState,
    pub content: Content<'a>,
    /// Below the box, such as a message from PAM. Can be empty.
    pub message: &'a str,
    /// Pressed once, and waiting for the second time.
    pub power: Option<Power>,
}
