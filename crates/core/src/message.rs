//! What zgreeter and greetd say to each other, see greetd-ipc(7).

use serde::Deserialize;
use zeroize::Zeroizing;

use crate::secret::Secret;

/// greetd's own messages are much shorter.
const LONGEST: usize = 64 * 1024;

pub enum Request {
    CreateSession {
        user: String,
    },
    /// Without a text, it confirms a message that is not a question.
    Answer(Option<Secret>),
    StartSession {
        command: String,
        environment: Vec<String>,
    },
    CancelSession,
}

impl Request {
    /// As it goes over the socket: the length, and then JSON. The buffer is overwritten when
    /// it is dropped, and is large enough from the start, because growing leaves a copy.
    pub fn frame(&self) -> Result<Zeroizing<Vec<u8>>, String> {
        // Every byte can become six, such as \u0001.
        let capacity = match self {
            Self::Answer(Some(secret)) => secret.as_str().len() * 6 + 128,
            _ => 1024,
        };
        let mut frame = Zeroizing::new(Vec::with_capacity(capacity));
        frame.extend([0; 4]);
        match self {
            Self::CreateSession { user } => {
                frame.extend(br#"{"type":"create_session","username":"#);
                json(&mut frame, user)?;
            }
            Self::Answer(answer) => {
                frame.extend(br#"{"type":"post_auth_message_response""#);
                if let Some(secret) = answer {
                    frame.extend(br#","response":"#);
                    json(&mut frame, secret.as_str())?;
                }
            }
            Self::StartSession {
                command,
                environment,
            } => {
                frame.extend(br#"{"type":"start_session","cmd":"#);
                json(&mut frame, &[command])?;
                frame.extend(br#","env":"#);
                json(&mut frame, environment)?;
            }
            Self::CancelSession => frame.extend(br#"{"type":"cancel_session""#),
        }
        frame.push(b'}');
        let length = u32::try_from(frame.len() - 4).map_err(|error| error.to_string())?;
        frame[..4].copy_from_slice(&length.to_ne_bytes());
        Ok(frame)
    }
}

fn json<T: serde::Serialize + ?Sized>(frame: &mut Vec<u8>, value: &T) -> Result<(), String> {
    serde_json::to_writer(frame, value).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Success,
    Error {
        error_type: ErrorType,
        description: String,
    },
    AuthMessage {
        auth_message_type: Question,
        auth_message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorType {
    AuthError,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    Visible,
    Secret,
    Info,
    Error,
}

/// Collects what arrives until a response is complete.
#[derive(Default)]
pub struct Reader(Vec<u8>);

impl Reader {
    pub fn add(&mut self, bytes: &[u8]) {
        self.0.extend(bytes);
    }

    pub fn take(&mut self) -> Result<Option<Response>, String> {
        let Some((length, rest)) = self.0.split_first_chunk::<4>() else {
            return Ok(None);
        };
        let length = u32::from_ne_bytes(*length) as usize;
        if length > LONGEST {
            return Err(format!("greetd sent a message of {length} bytes"));
        }
        let Some(payload) = rest.get(..length) else {
            return Ok(None);
        };
        let response = serde_json::from_slice(payload)
            .map_err(|error| format!("greetd sent something unknown: {error}"))?;
        self.0.drain(..4 + length);
        Ok(Some(response))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(request: &Request) -> String {
        let frame = request.frame().unwrap();
        let length = u32::from_ne_bytes(frame[..4].try_into().unwrap());
        assert_eq!(length as usize, frame.len() - 4);
        String::from_utf8(frame[4..].to_vec()).unwrap()
    }

    fn secret(text: &str) -> Secret {
        let mut secret = Secret::default();
        text.chars().for_each(|letter| secret.push(letter));
        secret
    }

    #[test]
    fn writes_requests() {
        assert_eq!(
            text(&Request::CreateSession { user: "me".into() }),
            r#"{"type":"create_session","username":"me"}"#
        );
        assert_eq!(
            text(&Request::Answer(Some(secret("a\"b\\é")))),
            r#"{"type":"post_auth_message_response","response":"a\"b\\é"}"#
        );
        assert_eq!(
            text(&Request::Answer(None)),
            r#"{"type":"post_auth_message_response"}"#
        );
        assert_eq!(
            text(&Request::CancelSession),
            r#"{"type":"cancel_session"}"#
        );
        let start = Request::StartSession {
            command: "river -no-xwayland".into(),
            environment: vec!["A=b".into()],
        };
        assert_eq!(
            text(&start),
            r#"{"type":"start_session","cmd":["river -no-xwayland"],"env":["A=b"]}"#
        );
    }

    #[test]
    fn a_password_never_makes_the_buffer_grow() {
        let request = Request::Answer(Some(secret(&"\u{1}".repeat(2000))));
        let frame = request.frame().unwrap();
        assert_eq!(frame.capacity(), 1024 * 6 + 128);
        assert!(frame.len() > 1024 * 6);
    }

    #[test]
    fn reads_responses_in_pieces() {
        let mut bytes = Vec::new();
        for text in [
            r#"{"type":"success"}"#,
            r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#,
            r#"{"type":"error","error_type":"auth_error","description":"no"}"#,
        ] {
            bytes.extend((text.len() as u32).to_ne_bytes());
            bytes.extend(text.as_bytes());
        }
        let mut reader = Reader::default();
        let mut responses = Vec::new();
        for byte in bytes {
            reader.add(&[byte]);
            responses.extend(reader.take().unwrap());
        }
        assert_eq!(responses.len(), 3);
        assert_eq!(responses[0], Response::Success);
        assert!(reader.0.is_empty());
    }

    #[test]
    fn refuses_damaged_responses() {
        for (length, text) in [
            (u32::MAX, ""),
            (0, ""),
            (2, "{}"),
            (4, "\u{0}\u{0}\u{0}\u{0}"),
            (15, r#"{"type":"what"}"#),
        ] {
            let mut reader = Reader::default();
            reader.add(&length.to_ne_bytes());
            reader.add(text.as_bytes());
            assert!(reader.take().is_err(), "{text}");
        }
    }
}
