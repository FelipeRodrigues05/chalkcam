use clap::Parser;

/// Chalkcam -- virtual camera with live annotations.
///
/// Opens a GTK4 window where you can draw on top of your webcam feed.
/// The composited video is published as a virtual camera visible in
/// Google Meet, Microsoft Teams and any V4L2-capable application.
#[derive(Parser, Debug)]
#[command(name = "chalkcam", version, about)]
pub struct Cli {
    /// List available cameras and virtual output devices, then exit.
    #[arg(long)]
    pub list_devices: bool,

    /// Path to the input camera device (e.g. /dev/video0).
    #[arg(long, value_name = "PATH")]
    pub camera: Option<String>,

    /// Path to the v4l2loopback output device (e.g. /dev/video10).
    #[arg(long, value_name = "PATH")]
    pub output: Option<String>,

    /// Output resolution in WxH format (e.g. 1280x720).
    #[arg(long, value_name = "WxH")]
    pub resolution: Option<String>,

    /// Use the built-in test source instead of a real webcam.
    #[arg(long)]
    pub test_source: bool,

    /// Run only the pipeline without the GTK4 UI.
    #[arg(long)]
    pub headless: bool,

    /// In headless mode, draw a fixed demo annotation (arrow + text).
    #[arg(long)]
    pub demo: bool,
}
