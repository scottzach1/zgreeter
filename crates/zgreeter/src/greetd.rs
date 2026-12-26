//! The socket to greetd.

use std::{
    io::{Read as _, Write as _},
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    time::Duration,
};

use zgreeter_core::message::{Reader, Request, Response};

/// greetd reads a request at once. Only its answers take long.
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Greetd {
    stream: UnixStream,
    reader: Reader,
}

impl Greetd {
    pub fn connect() -> Result<Self, String> {
        let path = std::env::var_os("GREETD_SOCK").ok_or("GREETD_SOCK is not set")?;
        let stream = UnixStream::connect(path)
            .and_then(|stream| stream.set_write_timeout(Some(PATIENCE)).map(|()| stream))
            .map_err(|error| format!("cannot reach greetd: {error}"))?;
        Ok(Self {
            stream,
            reader: Reader::default(),
        })
    }

    pub fn send(&mut self, request: &Request) -> Result<(), String> {
        self.stream
            .write_all(&request.frame()?)
            .map_err(|error| format!("cannot write to greetd: {error}"))
    }

    /// Reads what there is. Waits if there is nothing, so ask `poll` first.
    pub fn receive(&mut self) -> Result<Vec<Response>, String> {
        let mut bytes = [0; 4096];
        let count = self
            .stream
            .read(&mut bytes)
            .map_err(|error| format!("cannot read from greetd: {error}"))?;
        if count == 0 {
            return Err("greetd closed the connection".into());
        }
        self.reader.add(&bytes[..count]);
        std::iter::from_fn(|| self.reader.take().transpose()).collect()
    }
}

impl AsFd for Greetd {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}

/// Drops a login that a greeter has left behind when it crashed. greetd would refuse to begin
/// another one.
pub fn cancel() -> Result<(), String> {
    let mut greetd = Greetd::connect()?;
    greetd
        .stream
        .set_read_timeout(Some(PATIENCE))
        .map_err(|error| error.to_string())?;
    greetd.send(&Request::CancelSession)?;
    while greetd.receive()?.is_empty() {}
    Ok(())
}
