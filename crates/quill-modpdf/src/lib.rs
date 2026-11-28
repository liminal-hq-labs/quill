// quill-modpdf: the PDF module's logic over caller memory, and the program's side of the same calls.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The PDF kind of the module interface (`quill-modabi`'s [`PdfTableV1`](quill_modabi::PdfTableV1)), in two halves that a test drives
//! against each other on the host.
//!
//! [`flat`] is the module: a [`flat::Session`] holding one document, and one function for each operation of the table, each taking the
//! flat address of the struct the caller built. `win9x/mods/quillpdf` wraps them as the `extern "C"` entries of `QUILLPDF.DLL`. Every
//! address is checked before it is read (null, misaligned, a declared size below the struct's own) and a bad call answers a status; nothing
//! panics on a caller's input. The module writes the file with `quill-pdf`, keeps it, and hands it out by copy through `read`, so nothing
//! it allocates reaches the program (W9X-133).
//!
//! `host` (feature `host`) is the program: [`host::Remote`] is a `quill_pdfdoc::Writer` that builds those structs and calls an
//! [`host::Ops`] (the table's functions on Windows 95, the session directly in a test), reads the file back into the program's own memory
//! and closes the session.

#![no_std]
#![deny(clippy::float_arithmetic)]

extern crate alloc;

pub mod addr;
pub mod flat;
#[cfg(feature = "host")]
pub mod host;
