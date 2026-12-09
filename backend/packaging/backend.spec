# -*- mode: python ; coding: utf-8 -*-
#
# Builds the backend sidecar binary Tauri bundles and spawns (see
# src-tauri/src/sidecar.rs). Run natively per OS from the `backend/` directory:
#
#   pyinstaller packaging/backend.spec
#
# Produces backend/dist/email-intel-backend/ (--onedir, not --onefile: faster
# startup, and far easier to diagnose a missing-module error than a onefile
# self-extracting archive). CI then renames the executable inside to
# email-intel-backend-<target-triple>[.exe] and copies the whole onedir folder
# into src-tauri/binaries/ alongside it, since Tauri's sidecar mechanism expects
# the triple-suffixed name but the bundle still needs its sibling files/libs.
#
# Verified locally (arm64 macOS) to build and actually serve requests, including
# a real Postgres-backed /api/v1/datasets query -- this is not a guessed config.
from PyInstaller.utils.hooks import collect_all

datas = []
binaries = []
hiddenimports = [
    "uvicorn.loops.auto",
    "uvicorn.protocols.http.auto",
    "uvicorn.protocols.websockets.auto",
    "uvicorn.lifespan.on",
]

# scipy/scikit-learn/polars ship compiled Cython/Rust extension submodules that
# PyInstaller's static import analysis can't see; collect_all pulls in every
# submodule + data file each package needs, not just the ones a dependency scan
# would find. Known, documented PyInstaller pitfall for these three specifically.
# tzdata is pure data (no code importing it, so no static analysis would ever
# find it) that zoneinfo.ZoneInfo() reads at runtime -- needed on Windows, which
# has no system tz database for zoneinfo to fall back to (confirmed by a Windows
# CI run: ModuleNotFoundError: No module named 'tzdata', then
# ZoneInfoNotFoundError: 'No time zone found with key Asia/Kolkata').
for pkg in ("scipy", "sklearn", "polars", "tzdata"):
    pkg_datas, pkg_binaries, pkg_hiddenimports = collect_all(pkg)
    datas += pkg_datas
    binaries += pkg_binaries
    hiddenimports += pkg_hiddenimports

# SPECPATH is this .spec file's own directory (backend/packaging), provided by
# PyInstaller -- using it instead of relative/CWD-based paths means this spec
# builds correctly however it's invoked.
a = Analysis(
    [os.path.join(SPECPATH, "run_server.py")],
    pathex=[SPECPATH, os.path.join(SPECPATH, "..")],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
    optimize=0,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="email-intel-backend",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    console=True,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=True,
    upx_exclude=[],
    name="email-intel-backend",
)
