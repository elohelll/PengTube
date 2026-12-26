//! Starting programs from inside the title, through PengVIn's programs (mod interface 1.4), which
//! starts them from a helper that began before the title opened the GPU. They are cut off from
//! the network, as the title is, unless they ask for it.

use std::os::fd::BorrowedFd;

pub use pengvin_kit::pengvin_mod::programs::Started;

/// Starts `program` with `args`, with the network if `network`, `input` as its input, and
/// `extra` outputs past its errors.
pub fn run(
    program: &str,
    args: &[&str],
    network: bool,
    input: Option<BorrowedFd<'_>>,
    extra: usize,
) -> Result<Started, String> {
    let words = [&[program], args].concat();
    crate::with_host(|host| host.programs().start(&words, input, extra, network))
        .ok_or("PengTube is not running")?
        .map_err(|e| format!("cannot start {program}: {e}"))
}

/// Starts yt-dlp with `args`, with the network. What it keeps for the next time goes in PengTube's
/// own folder.
pub fn yt_dlp(args: &[&str]) -> Result<Started, String> {
    let kept = crate::with_host(|host| std::path::Path::new(host.data_dir()).join("yt-dlp"))
        .ok_or("PengTube is not running")?;
    let kept = kept.to_str().ok_or("PengTube's folder has an odd name")?;
    let args = [&["--cache-dir", kept], args].concat();
    run("yt-dlp", &args, true, None, 0)
}
