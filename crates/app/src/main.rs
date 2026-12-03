mod cli;
mod composition_root;
mod ui;

// Ensure dependencies are linked (stubs will use these in later milestones).
extern crate anyhow;
extern crate chalkcam_adapters_gst;
extern crate chalkcam_adapters_render;
extern crate chalkcam_adapters_system;
extern crate chalkcam_application;
extern crate chalkcam_domain;
extern crate gstreamer;
extern crate gtk4;
extern crate tracing;
extern crate tracing_subscriber;

use clap::Parser;
use cli::Cli;

fn main() {
    let cli = Cli::parse();

    // M0: just print the parsed arguments and exit successfully.
    println!("Chalkcam starting with options:");
    println!("  list_devices:  {}", cli.list_devices);
    println!(
        "  camera:        {}",
        cli.camera.as_deref().unwrap_or("(default)")
    );
    println!(
        "  output:        {}",
        cli.output.as_deref().unwrap_or("(default)")
    );
    println!(
        "  resolution:    {}",
        cli.resolution.as_deref().unwrap_or("1280x720")
    );
    println!("  test_source:   {}", cli.test_source);
    println!("  headless:      {}", cli.headless);
    println!("  demo:          {}", cli.demo);
}
