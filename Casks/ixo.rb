cask "ixo" do
  version "1.3.4"
  sha256 "46fce37361057ac2c55c74c8b5142f95a00812fa019e63d78566a000881c098f"

  url "https://github.com/ryhndastra/ixo/releases/download/v#{version}/Ixo-#{version}-macos-arm64.dmg"
  name "Ixo Browser"
  desc "Ultra-lightweight, privacy-first, GPU-accelerated native Rust web browser"
  homepage "https://github.com/ryhndastra/ixo"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "Ixo.app"

  zap trash: [
    "~/Library/Application Support/ixo",
    "~/Library/Caches/ixo",
    "~/Library/Preferences/com.ixo.browser.plist",
    "~/Library/Saved Application State/com.ixo.browser.savedState",
  ]
end
