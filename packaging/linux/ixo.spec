%global debug_package %{nil}
%define _build_id_links none
# Keep the bundle byte-for-byte: stripping changed libcef.so and friends, so small in-app
# updates (which check every Chromium file against the release list) never matched.
%global __os_install_post %{nil}

Name:           ixo
Version:        %{version}
Release:        1%{?dist}
Summary:        Ultra-lightweight, private, native Rust web browser
License:        MIT
URL:            https://github.com/ixo-project/ixo
AutoReqProv:    no

%description
Ixo is an ultra-lightweight, privacy-first, native Rust web browser
powered by Iced/wgpu and CEF with auto-hibernating tabs, built-in adblock-rust
Content Shield, and an AES-256-GCM encrypted password vault.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}/opt/ixo
mkdir -p %{buildroot}/usr/bin
mkdir -p %{buildroot}/usr/share/applications
mkdir -p %{buildroot}/usr/share/icons/hicolor/128x128/apps
mkdir -p %{buildroot}/usr/share/pixmaps
cp -a %{_sourcedir}/bundle/* %{buildroot}/opt/ixo/
ln -sf /opt/ixo/ixo %{buildroot}/usr/bin/ixo
sed 's|^Icon=ixo$|Icon=/usr/share/icons/hicolor/128x128/apps/ixo.png|' \
    %{_sourcedir}/ixo.desktop > %{buildroot}/usr/share/applications/ixo.desktop
chmod 644 %{buildroot}/usr/share/applications/ixo.desktop
install -m 644 %{_sourcedir}/logo_128.png %{buildroot}/usr/share/icons/hicolor/128x128/apps/ixo.png
install -m 644 %{_sourcedir}/logo_128.png %{buildroot}/usr/share/pixmaps/ixo.png

%post
if [ -f /opt/ixo/chrome-sandbox ]; then
    chown root:root /opt/ixo/chrome-sandbox || true
    chmod 4755 /opt/ixo/chrome-sandbox || true
fi
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true

%postun
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true

%files
/opt/ixo
/usr/bin/ixo
/usr/share/applications/ixo.desktop
/usr/share/icons/hicolor/128x128/apps/ixo.png
/usr/share/pixmaps/ixo.png
