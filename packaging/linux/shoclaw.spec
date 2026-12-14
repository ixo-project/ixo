%global debug_package %{nil}
%define _build_id_links none

Name:           shoclaw
Version:        %{version}
Release:        1%{?dist}
Summary:        Ultra-lightweight, private, native Rust web browser
License:        MIT
URL:            https://github.com/ryhndastra/shoclaw
AutoReqProv:    no

%description
Shoclaw is an ultra-lightweight, privacy-first, native Rust web browser
powered by Iced/wgpu and CEF with auto-hibernating tabs, built-in adblock-rust
Content Shield, and an AES-256-GCM encrypted password vault.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}/opt/shoclaw
mkdir -p %{buildroot}/usr/bin
mkdir -p %{buildroot}/usr/share/applications
mkdir -p %{buildroot}/usr/share/icons/hicolor/128x128/apps
cp -a %{_sourcedir}/bundle/* %{buildroot}/opt/shoclaw/
ln -sf /opt/shoclaw/shoclaw %{buildroot}/usr/bin/shoclaw
install -m 644 %{_sourcedir}/shoclaw.desktop %{buildroot}/usr/share/applications/shoclaw.desktop
install -m 644 %{_sourcedir}/logo_128.png %{buildroot}/usr/share/icons/hicolor/128x128/apps/shoclaw.png

%post
if [ -f /opt/shoclaw/chrome-sandbox ]; then
    chown root:root /opt/shoclaw/chrome-sandbox || true
    chmod 4755 /opt/shoclaw/chrome-sandbox || true
fi
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true

%postun
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true

%files
/opt/shoclaw
/usr/bin/shoclaw
/usr/share/applications/shoclaw.desktop
/usr/share/icons/hicolor/128x128/apps/shoclaw.png
