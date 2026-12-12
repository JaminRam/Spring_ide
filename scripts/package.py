"""Package a native release on its own host. Requires Python 3.11+."""
import platform
import plistlib
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path


def package(label):
    system = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}[platform.system()]
    cpu = {"amd64": "x64", "x86_64": "x64", "arm64": "arm64"}[platform.machine().lower()]
    if label != f"{system}-{cpu}":
        raise SystemExit(f"Runner is {system}-{cpu}, expected {label}")
    binary = "spring-ide.exe" if system == "windows" else "spring-ide"
    source = Path("target/release", binary).resolve()
    dist = Path("dist").resolve()
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        shutil.copytree("examples", root / "examples",
                        ignore=shutil.ignore_patterns(".pio", "*.sqlite3*", "__pycache__"))
        for name in ("LICENSE", "README.md"):
            shutil.copy(name, root)
        dest = root / binary
        if system == "macos":
            app = root / "Spring IDE.app"
            dest = app / "Contents" / "MacOS" / binary
            dest.parent.mkdir(parents=True)
            version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
            info = dict(CFBundleExecutable=binary, CFBundleName="Spring IDE",
                        CFBundleIdentifier="io.github.jaminram.spring-ide",
                        CFBundlePackageType="APPL", CFBundleVersion=version,
                        CFBundleShortVersionString=version, NSHighResolutionCapable=True)
            (app / "Contents" / "Info.plist").write_bytes(plistlib.dumps(info))
        shutil.copy2(source, dest)
        if system == "macos":
            # Local ad-hoc signature only. No Apple developer credentials in CI.
            subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
            subprocess.run(["codesign", "--verify", "--strict", app], check=True)
        subprocess.run([dest, "--help"], check=True)
        subprocess.run([dest, "run", "examples/readings.py"], cwd=root, check=True)
        subprocess.run([dest, "sqlite", "examples/report.sql", ":memory:"], cwd=root, check=True)
        if system == "windows":
            # Actions wraps these files in a ZIP on download.
            shutil.copytree(root, dist, dirs_exist_ok=True)
        else:
            # Preserve executable bits across the Actions artifact ZIP.
            shutil.make_archive(str(dist / f"Spring-IDE-{label}"), "gztar", root)


if __name__ == "__main__":
    package(sys.argv[1])
