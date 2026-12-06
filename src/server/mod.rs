//! A local HTTP server for previewing the site
mod mime;
mod serve_error;

use {
    crate::*,
    mime::mime_type,
    percent_encoding::percent_decode_str,
    serve_error::ServeError,
    std::{
        fs,
        path::{
            Path,
            PathBuf,
        },
        thread,
    },
    termimad::crossterm::style::Stylize,
    tiny_http::{
        Header,
        Request,
        Response,
        ResponseBox,
    },
};

pub struct Server {
    base_url: String,
    addr: String,
    static_path: PathBuf,
}

impl Server {
    pub fn new(
        static_path: PathBuf,
        port: u16,
    ) -> DdResult<Self> {
        let addr = format!("localhost:{port}");
        let base_url = format!("http://{addr}/");
        Ok(Self {
            base_url,
            addr,
            static_path,
        })
    }
    pub fn base_url(&self) -> &str {
        &self.base_url
    }
    pub fn run(self) -> DdResult<()> {
        let root = self
            .static_path
            .canonicalize()
            .map_err(|_| DdError::PathNotAccessible {
                path: self.static_path.clone(),
            })?;
        let server =
            tiny_http::Server::http(&self.addr).map_err(|e| DdError::Server(e.to_string()))?;
        for request in server.incoming_requests() {
            let root = root.clone();
            thread::spawn(move || respond(root, request));
        }
        Ok(())
    }
}

/// Answer a request, root being the canonicalized path of the site directory
fn respond(
    root: PathBuf,
    request: Request,
) {
    let url = request.url().split(['?', '#']).next().unwrap_or("");
    let response = match resolve(&root, url) {
        Ok(response) => response,
        Err(e) => {
            if let ServeError::Io(_) = e {
                eprintln!("{} {url}: {e}", "Error serving".red().bold());
            } else {
                info!("{} {url}: {e}", e.status_code());
            }
            e.response()
        }
    };
    if let Err(e) = request.respond(response) {
        debug!("failed to send response: {e}");
    }
}

fn resolve(
    root: &Path,
    url: &str,
) -> Result<ResponseBox, ServeError> {
    let rel_path = percent_decode_str(url)
        .decode_utf8()
        .map_err(|_| ServeError::InvalidUrl)?;
    let mut path = root.to_path_buf();
    for component in rel_path.split('/') {
        path.push(component);
    }
    let path = path.canonicalize()?;
    if !path.starts_with(root) {
        return Err(ServeError::OutsideSite);
    }
    if path.is_dir() {
        if !url.ends_with('/') {
            return Ok(redirect(&format!("{url}/")));
        }
        return file_response(&path.join("index.html"));
    }
    file_response(&path)
}

fn file_response(path: &Path) -> Result<ResponseBox, ServeError> {
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(ServeError::NotFound);
    }
    let mime = mime_type(path.extension().and_then(|e| e.to_str()));
    Ok(Response::from_file(file)
        .with_header(header("Content-Type", mime))
        .with_header(header("Cache-Control", "no-cache"))
        .boxed())
}

fn redirect(location: &str) -> ResponseBox {
    Response::empty(301)
        .with_header(header("Location", location))
        .boxed()
}

fn header(
    name: &str,
    value: &str,
) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid header")
}
