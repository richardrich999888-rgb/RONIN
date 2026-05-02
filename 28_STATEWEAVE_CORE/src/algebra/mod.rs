pub mod merge;
pub mod operation;

pub use merge::{merge, State, Value};
pub use operation::{Operation, OperationPayload, Timestamp};
