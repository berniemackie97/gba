# Feature & Roadmap Status

## Implemented

- Timer and DMA scaffolding wired to the scheduler with interrupt signalling.
- Workspace scaffolding with gba-core library and gba-frontend-cli reference front-end.
- Cycle-accurate scheduler with typed hardware events and regression tests.
- Cartridge loader with header validation, checksum checking, metadata exposure, and ROM abstraction APIs.
- System bus with memory mirrors for BIOS, WRAM/IWRAM, VRAM, palette RAM, OAM, SRAM, IO register stubs, and cartridge attachment.
- Interrupt controller with flag masking, acknowledgement, and master enable semantics.
- ARM7TDMI register file with banked mode switching, CPSR/SPSR management, THUMB instruction interpreter, and an initial ARM32 execution path (MOV/ADD/SUB/branch).
- Gba façade exposing load_rom, 
eset, and single-step execution for front-end integration.
- CLI front-end supporting ROM loading, configurable entry point, THUMB/ARM boot selection, adjustable step count, and optional verbose tracing.
- Comprehensive unit tests for cartridge parsing, bus wrapping, scheduler ordering, interrupt gating, register banking, and THUMB/ARM execution paths.
- Clippy (pedantic) clean build and full doc coverage for fallible/panicking APIs.

## In Progress / Planned

- **ARM instruction set**: ARM32 decoder/executor, PC pipeline emulation, and BL/BLX support.
- **Hardware timers & DMA (extended)**: cascading timers, reload/write capture behaviour, DMA source/destination addressing modes, and memory access pipelines.
- **PPU & Audio**: Pixel pipeline, palette blending, sprite/OAM timing, audio FIFOs, and mixer.
- **Persistence**: Save-memory backends (SRAM/FLASH/EEPROM) and battery-backed state management.
- **Debugging interfaces**: Instruction tracing, breakpoint management, register/memory inspectors, and scripting hooks.
- **Front-end UX**: SDL/Vulkan rendering surface, input handling, configuration files, and user profiles.
- **Tooling**: Continuous integration, release builds, benchmarks, fuzzing harnesses, and packaging.
- **Documentation**: Tutorial series, API references, and contribution guide expansion.

## Definition of Done

A subsystem is considered complete when it:

1. Presents a stable, documented API from gba-core.
2. Includes unit/integration coverage that exercises success and failure paths.
3. Participates in clippy- and rustdoc-clean builds.
4. Is demonstrated end-to-end inside at least one front-end and recorded under docs/.
