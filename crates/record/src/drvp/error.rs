use std::io;

/// A recording that couldn't be written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("the writer thread panicked")]
    WriterPanicked,
}
