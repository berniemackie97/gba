use std::fs;
use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use gba_core::Gba;
use tracing::{error, info};

#[derive(Parser, Debug)]
#[command(author, version, about = "Command-line interface for the gba-core emulator", long_about = None)]
struct Args {
    /// Path to a Game Boy Advance ROM image.
    #[arg(value_name = "ROM", required = false)]
    rom: Option<PathBuf>,

    /// Entry point address to jump to when resetting the CPU.
    #[arg(long, default_value_t = 0x0000_0000)]
    entry: u32,

    /// Boot the CPU in THUMB mode instead of ARM.
    #[arg(long, default_value_t = true)]
    thumb: bool,

    /// Number of instructions to execute before exiting.
    #[arg(long, default_value_t = 1)]
    steps: u64,

    /// Enable verbose logging (requires RUST_LOG).
    #[arg(long, default_value_t = false)]
    verbose: bool,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    init_tracing(args.verbose)?;

    let mut gba = Gba::new();

    if let Some(path) = &args.rom {
        let data = fs::read(path).with_context(|| format!("failed to read ROM at {path:?}"))?;
        let rom_len = data.len();
        gba.load_rom(data)?;
        info!(size = rom_len, "loaded cartridge");
    } else {
        info!("no ROM supplied; SRAM/WRAM will be zeroed");
    }

    gba.reset(args.entry, args.thumb);

    for step in 0..args.steps {
        match gba.step() {
            Ok(cycles) => {
                if args.verbose {
                    info!(
                        step,
                        cycles,
                        pc = format!("{:#010x}", gba.cpu().registers().pc()),
                        "executed instruction"
                    );
                }
            }
            Err(err) => {
                error!(?err, step, "CPU trap");
                break;
            }
        }
    }

    let cpu = gba.cpu();
    println!(
        "Completed {} steps. PC={:#010x} cycles={}",
        args.steps,
        cpu.registers().pc(),
        cpu.cycles()
    );

    Ok(())
}

fn init_tracing(verbose: bool) -> anyhow::Result<()> {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        if verbose {
            tracing_subscriber::EnvFilter::new("debug")
        } else {
            tracing_subscriber::EnvFilter::new("info")
        }
    });

    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .with_line_number(verbose)
        .with_file(verbose)
        .compact()
        .try_init()
        .or_else(|_| Ok(()))
}
