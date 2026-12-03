// Latest-value mailbox for passing frames between threads.

/// Placeholder to ensure the crossbeam-channel dependency is used.
pub type CommandSender = crossbeam_channel::Sender<()>;
pub type CommandReceiver = crossbeam_channel::Receiver<()>;
