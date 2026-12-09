// The latest Stable release's installers, from GitHub's API, so download links start the download.
// Without an answer, every link keeps pointing at the release page.
export const RELEASE_PAGE = 'https://github.com/kerwincarpede/nimble/releases/latest';
const API = 'https://api.github.com/repos/kerwincarpede/nimble/releases/latest';
const DOWNLOADS = 'https://github.com/kerwincarpede/nimble/releases/download/';
const FILES = { msi: /_x64_en-US\.msi$/, dmg: /_aarch64\.dmg$/, deb: /_amd64\.deb$/, rpm: /\.x86_64\.rpm$/, appimage: /_amd64\.AppImage$/ };
const KEY = 'nimble-release';

let asking;
export function latest() {
  asking ??= (async () => {
    try { const saved = JSON.parse(sessionStorage.getItem(KEY)); if (saved?.files) return saved; } catch { /* storage blocked */ }
    const reply = await fetch(API, { headers: { Accept: 'application/vnd.github+json' } });
    if (!reply.ok) return null;
    const { tag_name: tag, assets } = await reply.json();
    const files = {};
    for (const [kind, pattern] of Object.entries(FILES)) {
      const asset = assets?.find((a) => pattern.test(a.name) && a.browser_download_url?.startsWith(DOWNLOADS));
      if (asset) files[kind] = { name: asset.name, url: asset.browser_download_url };
    }
    const release = { version: String(tag ?? '').replace(/^v/, ''), files };
    try { sessionStorage.setItem(KEY, JSON.stringify(release)); } catch { /* storage blocked */ }
    return release;
  })().catch(() => null);
  return asking;
}

// Points each [data-file] link at its installer, and names the file where the link has a <code>.
export async function linkFiles(root = document) {
  const release = await latest();
  if (!release) return null;
  root.querySelectorAll('[data-file]').forEach((a) => {
    const file = release.files[a.dataset.file];
    if (!file) return;
    a.href = file.url;
    const name = a.querySelector('code');
    if (name) name.textContent = file.name;
  });
  root.querySelectorAll('[data-version]').forEach((el) => { if (release.version) el.textContent = `Nimble ${release.version}`; });
  return release;
}
