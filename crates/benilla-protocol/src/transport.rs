use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[cfg(not(target_family = "wasm"))]
pub trait ClientStreamTarget: Send {}

#[cfg(not(target_family = "wasm"))]
impl<T: Send> ClientStreamTarget for T {}

#[cfg(target_family = "wasm")]
pub trait ClientStreamTarget {}

#[cfg(target_family = "wasm")]
impl<T> ClientStreamTarget for T {}

/// One ordered, reliable connection. Protocol code sees only the byte stream and the small
/// set of socket controls the client uses while managing a link.
pub trait ClientStream: Read + Write + ClientStreamTarget {
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()>;

    fn set_tcp_nodelay(&self, enabled: bool) -> io::Result<()> {
        let _ = enabled;
        Ok(())
    }

    /// Whether one byte can be read without waiting.
    fn poll_readable(&mut self) -> io::Result<bool>;

    /// Make another handle to the same byte stream, as `TcpStream::try_clone`.
    fn try_clone_box(&self) -> io::Result<Box<dyn ClientStream>>;
}

pub(crate) struct TcpClientStream(pub(crate) TcpStream);

impl Read for TcpClientStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for TcpClientStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl ClientStream for TcpClientStream {
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.0.set_read_timeout(timeout)
    }

    fn set_tcp_nodelay(&self, enabled: bool) -> io::Result<()> {
        self.0.set_nodelay(enabled)
    }

    fn poll_readable(&mut self) -> io::Result<bool> {
        self.0.set_nonblocking(true)?;
        let result = self.0.peek(&mut [0; 1]);
        self.0.set_nonblocking(false)?;
        match result {
            Ok(0) => Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            Ok(_) => Ok(true),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    fn try_clone_box(&self) -> io::Result<Box<dyn ClientStream>> {
        Ok(Box::new(TcpClientStream(self.0.try_clone()?)))
    }
}

pub(crate) fn tcp(stream: TcpStream) -> Box<dyn ClientStream> {
    Box::new(TcpClientStream(stream))
}
