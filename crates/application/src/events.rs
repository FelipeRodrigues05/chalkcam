// Pipeline events sent to the UI.

/// A placeholder sender/receiver pair type alias for future use.
pub type EventSender = async_channel::Sender<()>;
pub type EventReceiver = async_channel::Receiver<()>;
