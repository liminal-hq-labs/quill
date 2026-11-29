// The decoder seam: which code decodes the pictures that are not plain BMP, and what happens when the module that holds it is absent.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every picture kind but plain BMP is decoded through a [`Decoders`] (docs/plans/modules.md ARCH-40): [`Static`] runs the decoder
//! linked into the program, [`Missing`] answers that there is none (the host tests use it for the absent-module path), and
//! [`Installed`] calls the decoder a shell put in with [`install`]. `render` uses [`Installed`] in a build with the `modular` feature
//! (QUILLDOS.EXE, whose PNG decoder lives in `QUILLPIC.DMD`) and [`Static`] in every other build, so `App` and the painters never know
//! which they have.
//!
//! With `modular` the PNG decoder is not compiled in at all: that is what makes the program smaller. The feature only removes code, and
//! a program that turns it on must [`install`] a decoder (or every PNG shows the grey box).

use crate::WINDOW;
use quill_formats::io::Source;
use quill_image::ImageError;

/// The container id of PNG in a document's picture table (0 is BMP, which is never decoded through here).
pub const PNG: u16 = 1;

/// Decodes the pictures that are not plain BMP.
pub trait Decoders {
	/// Decodes the picture of container `kind` whose file `source` reads (`src_h` rows tall, as the document records it), scaled to `out_w` by `out_h`, and calls `emit(k, rgb)` for each
	/// of its rows in the order the scaler makes them (`k` counting from 0 at the top), red, green and blue for each pixel. `window` is
	/// the inflater's working memory for a decoder that needs one. An absent or refused decoder answers
	/// [`ImageError::Unsupported`] and emits nothing.
	#[allow(clippy::too_many_arguments)]
	fn decode(
		&mut self,
		kind: u16,
		source: &mut dyn Source,
		src_h: u32,
		out_w: usize,
		out_h: u32,
		window: &mut [u8; WINDOW],
		emit: &mut dyn FnMut(u32, &[u8]),
	) -> Result<(), ImageError>;
}

/// The decoders linked into the program (every build without the `modular` feature).
#[cfg(not(feature = "modular"))]
pub struct Static;

#[cfg(not(feature = "modular"))]
impl Decoders for Static {
	#[allow(clippy::too_many_arguments)]
	fn decode(
		&mut self,
		kind: u16,
		source: &mut dyn Source,
		src_h: u32,
		out_w: usize,
		out_h: u32,
		window: &mut [u8; WINDOW],
		emit: &mut dyn FnMut(u32, &[u8]),
	) -> Result<(), ImageError> {
		use quill_image::scale::Scaler;
		if kind != PNG {
			return Err(ImageError::Unsupported);
		}
		let mut scaler = Scaler::new(src_h, out_w, out_h);
		quill_image::png::decode_rows(&mut Dyn(source), window, |_, rgb| {
			scaler.push(rgb, |k, row| emit(k, row))
		})
		.map(|_| ())
	}
}

/// A `dyn Source` as the sized reader the decoders take.
#[cfg(not(feature = "modular"))]
struct Dyn<'a>(&'a mut dyn Source);

#[cfg(not(feature = "modular"))]
impl Source for Dyn<'_> {
	fn read(&mut self, out: &mut [u8]) -> usize {
		self.0.read(out)
	}
}

/// A decoder that is not there: every picture is refused and the calls are counted, so a test can see that the seam was asked.
#[derive(Default)]
pub struct Missing {
	pub asked: u32,
}

impl Decoders for Missing {
	#[allow(clippy::too_many_arguments)]
	fn decode(
		&mut self,
		_kind: u16,
		_source: &mut dyn Source,
		_src_h: u32,
		_out_w: usize,
		_out_h: u32,
		_window: &mut [u8; WINDOW],
		_emit: &mut dyn FnMut(u32, &[u8]),
	) -> Result<(), ImageError> {
		self.asked += 1;
		Err(ImageError::Unsupported)
	}
}

/// The function a shell installs: what [`Decoders::decode`] is, as a plain function so no state crosses the seam.
pub type Hook = fn(
	kind: u16,
	source: &mut dyn Source,
	src_h: u32,
	out_w: usize,
	out_h: u32,
	window: &mut [u8; WINDOW],
	emit: &mut dyn FnMut(u32, &[u8]),
) -> Result<(), ImageError>;

static HOOK: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// Puts `hook` in as the decoder of [`Installed`]. A program calls this once at start, before it paints.
pub fn install(hook: Hook) {
	HOOK.store(hook as usize, core::sync::atomic::Ordering::Relaxed);
}

/// The decoder a shell [`install`]ed, or none (every picture refused).
pub struct Installed;

impl Decoders for Installed {
	#[allow(clippy::too_many_arguments)]
	fn decode(
		&mut self,
		kind: u16,
		source: &mut dyn Source,
		src_h: u32,
		out_w: usize,
		out_h: u32,
		window: &mut [u8; WINDOW],
		emit: &mut dyn FnMut(u32, &[u8]),
	) -> Result<(), ImageError> {
		match HOOK.load(core::sync::atomic::Ordering::Relaxed) {
			0 => Err(ImageError::Unsupported),
			f => {
				// SAFETY: the value was stored from a `Hook` by `install`, the only writer.
				let hook = unsafe { core::mem::transmute::<usize, Hook>(f) };
				hook(kind, source, src_h, out_w, out_h, window, emit)
			}
		}
	}
}
