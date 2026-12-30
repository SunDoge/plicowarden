# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.7](https://github.com/SunDoge/plicowarden/compare/v0.1.6...v0.1.7) - 2026-12-30

### Added

- *(security)* default vault locking to app restart
- *(security)* support system idle and session-based vault locking
- refresh vault UI and add Quick Access, advanced search and delta updates

### Fixed

- *(ui)* keep the sidebar toggle stationary during transitions
- *(ui)* keep sidebar selection visible when focus moves

### Other

- *(display)* check Windows caption height against the rendered titlebar
- *(deps)* update Plico to 0.13.0
- *(ui)* use plico-shadcn for vault controls

## [0.1.6](https://github.com/SunDoge/plicowarden/compare/v0.1.5...v0.1.6) - 2026-12-22

### Added

- *(ui)* adopt Plico desktop controls across the vault and settings
- *(vault)* reveal hidden custom fields in item details and editor
- *(ssh)* support Windows OpenSSH with a restricted named pipe
- *(ui)* animate unlock backgrounds and restore grouped vault navigation
- *(packaging)* support per-user and all-users NSIS installation
- *(ui)* unify vault panes and add adaptive glass window chrome
- *(pin)* support opt-in PIN unlock across restarts
- *(browser)* approve Bitwarden extension unlocks from the desktop
- *(ui)* add pointer lighting and remember window geometry
- *(packaging)* offer BLAKE3 checksums alongside SHA-256
- *(vault)* expand SDK tools and refine the desktop UI on Plico 0.10
- *(send)* share encrypted text and files with Bitwarden Send

### Fixed

- *(ui)* stabilize vault transitions, field layout and Windows resizing
- *(ui)* use centered Windows caption controls
- *(settings)* tighten sheet spacing, reset tab scrolling and localize values
- *(desktop)* adopt Plico native window and menu fixes and bundle the Windows runtime
- *(window)* update Plico for Windows maximize and title bar double-clicks
- *(ci)* install xkbcommon X11 dependencies for Linux builds and packages
- *(pin)* verify the master password first and require matching PINs before saving

### Other

- *(desktop)* register only required Plico services
- *(deps)* upgrade Plico to 0.10.2 and register desktop services
- *(ui)* use Plico's platform-aware desktop header bar
- *(ui)* migrate seven vault scenarios to Tyle and exclude report copies from Bun
- *(ui)* verify virtualized rows independently of window chrome
- *(deps)* update Plico to c8cde97f for nested fragment reuse
- *(ui)* capture vault chrome and list focus across desktop sizes
- *(packaging)* restore SHA-256-only release checksums
- package desktop releases with Anvix and mise
- *(deps)* update Plico to 0.9.1

## [0.1.5](https://github.com/SunDoge/plicowarden/compare/v0.1.4...v0.1.5) - 2026-12-14

### Added

- *(security)* add per-account PIN unlock until app exit

### Fixed

- *(deps)* replace yanked owned_ttf_parser and update ab_glyph

### Other

- *(deps)* upgrade Plico to 0.9.0 and migrate frame layout calls

## [0.1.4](https://github.com/SunDoge/plicowarden/compare/v0.1.3...v0.1.4) - 2026-12-10

### Added

- add local logs and a flight recorder

### Fixed

- *(security)* harden device login, export, and clipboard

### Other

- remove explicit Rust module paths

## [0.1.3](https://github.com/SunDoge/plicowarden/compare/v0.1.2...v0.1.3) - 2026-12-09

### Fixed

- *(ui)* preserve focus when dragging the title bar
- *(security)* remediate audit findings and update Plico

### Other

- stop warming release caches on push

## [0.1.2](https://github.com/SunDoge/plicowarden/compare/v0.1.1...v0.1.2) - 2026-12-03

### Added

- update Plico and expand vault workflows
- add a Nix environment for virtual desktop development
- *(auth)* unlock cached vaults with Windows Hello
- update Plico and add experimental Touch ID unlock
- *(ui)* refresh vault styling and distinguish unlock from sign-in

### Fixed

- *(macos)* explain Touch ID signing requirements
- *(deps)* update Plico for desktop UI fixes

### Other

- add image to README for visual representation

## [0.1.1](https://github.com/SunDoge/plicowarden/compare/v0.1.0...v0.1.1) - 2026-11-17

### Added

- *(packaging)* add native desktop installers

## [0.1.0](https://github.com/SunDoge/plicowarden/releases/tag/v0.1.0) - 2026-11-16

### Added

- publish initial Plicowarden source

### Fixed

- *(windows)* keep account worker channels alive
- *(ci)* gate Unix SSH agent internals
- *(ui)* load demo favicons and refine sidebar motion

### Other

- *(ci)* remove network timing from host failure case
- *(demo)* use neutral sample identity
- streamline project overview
- *(workspace)* move sdk into crates
- *(testing)* focus recipes on visual review
