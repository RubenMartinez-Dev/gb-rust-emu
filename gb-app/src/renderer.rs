/// Copy the emulator's RGBA framebuffer into the `pixels` surface buffer.
///
/// Both buffers are 160 × 144 × 4 bytes (RGBA). A simple memcpy is all that's
/// needed because `pixels` also uses RGBA in the same layout.
pub fn blit(surface: &mut [u8], framebuffer: &[u8]) {
    let len = surface.len().min(framebuffer.len());
    surface[..len].copy_from_slice(&framebuffer[..len]);
}
