# Architecture Overview

This workspace hosts a two-crate solution:

- gba-core: the reusable emulation library that supplies the CPU, system bus, cartridge loader, interrupt controller, scheduler, and a high-level Gba façade.
- gba-frontend-cli: a command-line harness that exercises the core library, performs ROM loading, initialises tracing, and steps the emulator for debugging.

## Subsystem Layout

gba-core is organised by hardware responsibility:

- cpu: Implements the banked ARM7TDMI register file, CPSR/SPSR management, and a THUMB instruction interpreter. ARM mode currently reports CpuError::ArmNotImplemented until the 32-bit decoder is ready.
- us: Provides byte/halfword/word reads and writes across BIOS, WRAM/IWRAM, VRAM, palette RAM, OAM, SRAM, and the optional Game Pak, delegating IO blocks to helpers. Storage that mirrors hardware word sizes is heap allocated to avoid stack bloat.
- cartridge: Parses Game Pak headers, exposes metadata, and ensures header checksums are validated before ROM attachment.
- interrupts: Offers a typed bitflag wrapper over IE/IF/IME with high-level helpers for service decisions.
- scheduler: Owns cycle timestamps and deterministic dispatch queues for timers, DMA, and display events.
- gba: Coordinates CPU, bus, and scheduler lifecycles, surfacing a single reset/step API for front-ends.

The CLI crate depends on gba-core, builds a tracing subscriber around the standard 	racing ecosystem, and exposes ergonomic flags (--entry, --thumb, --steps, --verbose).

## Control Flow

1. Front-ends construct a Gba, optionally load a ROM, and call eset(entry, thumb).
2. Gba::step delegates to Cpu::step, which fetches via the bus, executes THUMB instructions against the register file, and returns the consumed cycle count.
3. The system bus mediates all memory access, calling into cartridge data or mirrored RAM blocks as needed; interrupt registers are surfaced via typed getters/setters.
4. The scheduler is prepared for subsystem integration (timers, DMA, display) and provides an event queue the CPU/front-end can poll while advancing emulation time.

Diagnostics rely on the 	racing crate, and tests cover cartridge validation, bus mirroring, scheduler ordering, interrupt gating, register banking behaviour, and representative THUMB control flow.
