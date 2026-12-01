"""Refresh notices from the locked Windows dependency sources in Cargo's shared cache."""
import hashlib
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
arguments = ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"]
if (root / "Cargo.lock").exists():
    arguments.append("--locked")
metadata = json.loads(subprocess.check_output(
    arguments,
    cwd=root, text=True,
))
used = {node["id"] for node in metadata["resolve"]["nodes"]}
sections = [
    "Pudding Pet uses the following open-source components.\n"
    "Source and corresponding license texts: https://github.com/Pudding-Player/pudding-pet\n"
    "The desktop executable embeds these notices and the project LICENSE as Windows resources.\n"
    "The web player and P2L runtime are from PSD2Live v3.6.7.\n"
    "Microsoft's statically linked C/C++ runtime and WebView2 loader remain Microsoft components; "
    "WebView2 Runtime is supplied by the operating system.\n"
    "https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution\n"
]
seen = {}
for package in sorted(metadata["packages"], key=lambda item: (item["name"], item["version"])):
    if package["id"] not in used or package["name"] == "pudding-pet":
        continue
    directory = Path(package["manifest_path"]).parent
    heading = f'{package["name"]} {package["version"]} ({package.get("license") or "See upstream license"})'
    texts = []
    for path in sorted(directory.iterdir()):
        if path.is_file() and path.name.lower().startswith(("license", "copying", "notice", "copyright")):
            content = path.read_text(encoding="utf-8", errors="replace").strip()
            key = hashlib.sha256(content.encode()).hexdigest()
            if key in seen:
                texts.append(f"{path.name}: same license text as {seen[key]}.")
            else:
                seen[key] = heading
                texts.append(path.name + "\n\n" + content)
    sections.append(heading + "\n" + (package.get("repository") or "") + "\n\n" + "\n\n".join(texts))
(root / "THIRD_PARTY_NOTICES.txt").write_text("\n\n--------------------\n\n".join(sections) + "\n", encoding="utf-8")
print(f"Updated notices for {len(used) - 1} locked Windows dependencies.")
