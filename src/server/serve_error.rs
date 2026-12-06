use {
    super::header,
    std::{
        fmt,
        io,
    },
    tiny_http::{
        Response,
        ResponseBox,
    },
};

/// Why a request can't be answered
#[derive(Debug)]
pub enum ServeError {
    /// The decoded URL isn't a valid path
    InvalidUrl,
    /// The path leads outside the site directory
    OutsideSite,
    NotFound,
    Io(io::Error),
}

impl From<io::Error> for ServeError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Self::NotFound,
            io::ErrorKind::InvalidInput | io::ErrorKind::InvalidFilename => Self::InvalidUrl,
            _ => Self::Io(e),
        }
    }
}

impl fmt::Display for ServeError {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            Self::InvalidUrl => write!(f, "Invalid URL"),
            Self::OutsideSite => write!(f, "Path outside the site"),
            Self::NotFound => write!(f, "Not Found"),
            Self::Io(e) => write!(f, "IO error: {e}"),
        }
    }
}

impl ServeError {
    pub fn status_code(&self) -> u16 {
        match self {
            Self::InvalidUrl => 400,
            Self::OutsideSite => 403,
            Self::NotFound => 404,
            Self::Io(_) => 500,
        }
    }
    pub fn response(&self) -> ResponseBox {
        Response::from_string(self.to_string())
            .with_status_code(self.status_code())
            .with_header(header("Content-Type", "text/plain; charset=utf-8"))
            .boxed()
    }
}
