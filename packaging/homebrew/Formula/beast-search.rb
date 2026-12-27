# Homebrew formula for priaansh-gupta/homebrew-search
class BeastSearch < Formula
  desc "Zero-key, single-binary Rust web search, stealth TLS fetch, crawl, and MCP server"
  homepage "https://github.com/priaansh-gupta/beast-search"
  version "0.4.5"
  license "AGPL-3.0-only"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-aarch64-apple-darwin.tar.gz"
      sha256 "82b9ebf292dea22a2d8ba47d52286919ac6fbc573cf02fc45c13cfd39d689321"
    else
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-x86_64-apple-darwin.tar.gz"
      sha256 "34c21bfa4f5c1f62ee9127afd6761ed65183342f83bb17b810bda9e23db25608"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-aarch64-unknown-linux-musl.tar.gz"
      sha256 "724a4dbbf8b4626dd16338803705f3c84ad81ce69eaf0529773b1ca00321bc05"
    else
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-x86_64-unknown-linux-musl.tar.gz"
      sha256 "c41aca21c2362ff4a9cd8ae666c67b2067d206e65f9dc850a3d1347148845942"
    end
  end

  def install
    bin.install "bs"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/bs --version")
  end
end
