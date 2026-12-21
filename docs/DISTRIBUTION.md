# Ixo Browser — Package Manager Distribution Guide

Ixo Browser publishes **100% free, zero-external-hosting** package repositories and manifests automatically from GitHub Actions (`.github/workflows/release.yml`) on every stable `v*` release tag.

---

## Status Matrix

| Ecosystem | Command | Automation | One-Time Setup Required |
| :--- | :--- | :--- | :--- |
| **Debian / Ubuntu / Mint (`apt`)** | `sudo apt install ixo` | Automatic (flat APT repo uploaded directly to GitHub Releases) | None — works out of the box |
| **Fedora / RHEL / openSUSE (`dnf`)** | `sudo dnf install ixo` | Automatic (`createrepo_c --baseurl` → GitHub Releases CDN, metadata on GitHub Pages) | Enable **Settings → Pages → Source: GitHub Actions** once |
| **Nix / NixOS (`flake.nix`)** | `nix run github:ixo-project/ixo` | Automatic (`packaging/nix/release.json` updated on every tag) | None — works out of the box |
| **Windows (`Scoop`)** | `scoop bucket add ixo https://github.com/ixo-project/ixo.git && scoop install ixo/ixo` | Automatic (`bucket/ixo.json` updated on every tag) | None — works out of the box |
| **macOS (`Homebrew`)** | `brew tap ixo-project/ixo https://github.com/ixo-project/ixo.git && brew install --cask --no-quarantine ixo-project/ixo/ixo` | Automatic (`Casks/ixo.rb` updated on every tag) | None — works out of the box |
| **Arch Linux (`AUR: ixo-bin`)** | `yay -S ixo-bin` | Auto-generated `packaging/aur/PKGBUILD` + `.SRCINFO`; auto-pushes when `AUR_SSH_PRIVATE_KEY` secret is set | 1-time AUR account + SSH key |
| **Windows (`WinGet: Ixo.Browser`)** | `winget install Ixo.Browser` | Auto-generated Schema 1.6.0 manifests in `packaging/winget/`; auto-PRs via `winget-releaser` when `WINGET_TOKEN` secret is set | 1-time initial PR to `microsoft/winget-pkgs` + Classic PAT |

---

## One-Time Free Setup Checklist (Maintainer)

### 1. Enable GitHub Pages (Activates Fedora/RHEL `dnf` Repo)
1. Open your GitHub repository → **Settings → Pages**.
2. Under **Build and deployment → Source**, select **GitHub Actions**.
3. On the next `v*` tag release (or re-run of `publish-dnf-pages`), `https://ixo-project.github.io/ixo/rpm/` goes live automatically with `< 10 KB` `repodata/` pointing DNF straight to the GitHub Releases `.rpm` binary.

### 2. Arch Linux AUR (`ixo-bin`) — Optional Auto-Push
1. Create a free account at [aur.archlinux.org](https://aur.archlinux.org/) and add an SSH public key in your AUR profile.
2. Push the initial `packaging/aur/{PKGBUILD,.SRCINFO,ixo-bin.install}` once to `ssh://aur@aur.archlinux.org/ixo-bin.git` (or simply set the secrets below — CI clones and pushes automatically on every release):
   - Repository Secret `AUR_SSH_PRIVATE_KEY`: private SSH key registered on AUR
   - Repository Secret `AUR_USERNAME` (optional, default `Sho`)
   - Repository Secret `AUR_EMAIL` (optional, default `sho@ixo.dev`)

### 3. Windows WinGet (`Ixo.Browser`) — Optional Auto-PR
1. Fork `microsoft/winget-pkgs` and open **one initial PR** copying the folder generated in `packaging/winget/manifests/i/Ixo/Browser/<version>/` into `manifests/i/Ixo/Browser/<version>/` (or run `wingetcreate submit`).
2. Once merged, add Repository Secret `WINGET_TOKEN` (GitHub Classic PAT with `public_repo` scope). Every future `v*` release automatically opens an update PR to `microsoft/winget-pkgs`.

### 4. Optional GPG Signing for APT Repo
By default, users add the APT flat repo with `[trusted=yes]`. To publish GPG-signed `Release.gpg`, `InRelease`, and `ixo-archive-keyring.asc` automatically, set:
- Repository Secret `REPO_GPG_PRIVATE_KEY` (ASCII-armored GPG private key)
- Repository Secret `REPO_GPG_PASSPHRASE` (if key has a passphrase)

### 5. Optional Dedicated Homebrew Tap (`ixo-project/homebrew-tap`)
Users can already tap directly from this repo. If you want the shorter `brew install --cask ixo-project/tap/ixo` command, create an empty public repo `ixo-project/homebrew-tap`, set Repository Variable `HOMEBREW_TAP_REPO=ixo-project/homebrew-tap` and Secret `HOMEBREW_TAP_TOKEN` (PAT with `repo` scope), and CI will sync `Casks/ixo.rb` automatically on every release.
