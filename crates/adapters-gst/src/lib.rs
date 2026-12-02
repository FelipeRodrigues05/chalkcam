pub mod discovery;
pub mod source;
pub mod test_source;
pub mod v4l2_output;

// Ensure dependencies are linked (stubs will use these in later milestones).
extern crate chalkcam_application;
extern crate chalkcam_domain;
extern crate gstreamer;
extern crate gstreamer_app;
extern crate gstreamer_video;
extern crate thiserror;
extern crate tracing;
extern crate v4l;
