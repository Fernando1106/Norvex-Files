"""Gives this copy of rustyfiles its own name, Norvex Files, so that both can be installed on one PC.

    python tools/norvex/rename.py            # rewrites the files
    python tools/norvex/rename.py --check    # changes nothing; exit code 1 when something still has the old name

Safe to run again: after taking a new version of the original, run it once more and it renames only what came in.

Two forms of the name:
  * text a person reads       -> "Norvex Files"
  * files, folders, registry, pipes, window classes -> "norvexfiles"

Left alone on purpose:
  * comments, LICENSE and the notices (the original author's credit), and every web address;
  * the RUSTYFILES_* environment variables and `rustyfiles::` action names (keymap files hold them);
  * rf-nearby's protocol names (Ferry keeps talking to the original) and HyperDownload's host.json key;
  * the original's Microsoft Store package name, and the names of the asset files.
"""
import json
import pathlib
import re
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
ROOT = pathlib.Path(__file__).resolve().parents[2]
LOC = ROOT / "crates" / "rf-app" / "locales"

TOKEN = re.compile(
    r"""//[^\n]*|/\*.*?\*/|b?r(?P<h>\#*)"(?P<raw>.*?)"(?P=h)|b?"(?P<str>(?:\\.|[^"\\])*)"|'(?:\\.[^'\n]*|[^'\\\n])'""", re.S
)
TRANSLATED = re.compile(r"\b(?:t!|tx|tr|t)\(\s*$")
# (kept as it is, wherever it stands)
KEEP = re.compile(
    r"""https?://[^\s"'<>)]*|gelenmedya[./]rustyfiles[\w-]*|discord\.gg/rustyfiles|r/rustyfilesapp|(?<![\w.])rustyfiles\.com\b"""
    r"""|rustyfiles::|rustyfiles_desktop::|(?-i:RUSTYFILES_\w+)|(?:assets/)?rustyfiles(?:-small|-wordmark)?\.(?:ico|svg|png|rc)\b""",
    re.I,
)
# (a file, folder or command inside a text)
FILEISH = re.compile(
    r"""(?<=\\)rustyfiles|rustyfiles(?=\\|_dialog|/|\.(?:exe|log|toml|Archive)|-(?:shellguard|open|launcher|elevated|helper|exe|test)\b| convert\b| --)""",
    re.I,
)
ANY = re.compile("rustyfiles", re.I)
# exact literals that are shown to a person although they are one word: file -> how many the file has
SHOWN = {
    "crates/rf-app/src/background.rs",
    "crates/rf-app/src/bench_view.rs",
    "crates/rf-app/src/settings_view.rs",
    "crates/rf-shellguard/src/messages.rs",
    "crates/rf-win/src/bench.rs",
    "crates/rf-win/src/shell_window.rs",
    "crates/rf-win/src/tray.rs",
}
SHOWN_AFTER = re.compile(r'(?:"ApplicationName", |"ApplicationCompany", |RelaunchDisplayNameResource, &PROPVARIANT::from\()$')
# literals another program reads
# (and a test's misspelt RUSTYFILES_ variable, which keeps its prefix like the real ones)
FOREIGN = {("crates/rf-app/src/hyperdownload.rs", "rustyfiles"), ("crates/rf-app/src/shell/cover.rs", "rustyfiles_desktop_folder")}
SKIP = ("crates/rf-mac/", "crates/rf-nearby/", "crates/rf-settings/src/norvex.rs")

# The original's files for its own GitHub: workflows tied to its author's accounts (some run by themselves every few hours), who
# reviews its changes, its sponsor button and its community's links. Ours is norvex-release.yml.
THEIRS = [f".github/workflows/{n}.yml" for n in ("badges", "cache", "ci", "fuzz", "moderate", "release", "sign-test", "virustotal")]
THEIRS += [".github/CODEOWNERS", ".github/FUNDING.yml", ".github/ISSUE_TEMPLATE/bug_report.yml", ".github/ISSUE_TEMPLATE/config.yml"]


def cased(word):
    if word.isupper():
        return "NORVEXFILES"
    return {"R": "Norvex", "r": "norvex"}[word[0]] + ("Files" if word[5] == "F" else "files")


def identifier(text):
    return ANY.sub(lambda m: cased(m.group()), text)


def _outside(text, change):
    """`change` on the parts of `text` that KEEP does not name."""
    out, at = [], 0
    for m in KEEP.finditer(text):
        out += [change(text[at : m.start()]), m.group()]
        at = m.end()
    return "".join(out) + change(text[at:])


def shown(text):
    def change(part):
        part = re.sub(r"rustyfiles\.lnk", "Norvex Files.lnk", part, flags=re.I)
        part = FILEISH.sub(lambda m: cased(m.group()), part)
        return ANY.sub("Norvex Files", part)

    # (looked at whole first, so that what stands before and after a kept part still counts)
    return _outside(text, change)


def ident(text):
    return _outside(re.sub(r"rustyfiles\.lnk", "Norvex Files.lnk", text), identifier)


def rust(path, text):
    out, at = [], 0
    everything_shown = path.endswith("i18n_en.rs")

    def code(part):
        return part.replace("rustyfiles_dialog", "norvexfiles_dialog")

    for m in TOKEN.finditer(text):
        out.append(code(text[at : m.start()]))
        at = m.end()
        whole = m.group()
        group = "raw" if m.group("raw") is not None else "str"
        value = m.group(group)
        if value is None or not ANY.search(value) or (path, value) in FOREIGN:
            out.append(whole)
            continue
        before = text[max(0, m.start() - 70) : m.start()]
        person = everything_shown or " " in value.strip() or TRANSLATED.search(before)
        person = person or (value == "rustyfiles" and (path in SHOWN or SHOWN_AFTER.search(before)) and not before.endswith(".contains("))
        new = shown(value) if person else ident(value)
        s = m.start(group) - m.start()
        out.append(whole[:s] + new + whole[s + len(value) :])
    return "".join(out) + code(text[at:])


def fnv(key):
    h = 0x811C9DC5
    for b in key.encode("utf-8"):
        h = ((h ^ b) * 0x01000193) & 0xFFFFFFFF
    return f"{h:08x}"


def locales():
    """The translations: their texts, and their ids (a hash of the Turkish text, which changes with the name)."""
    source = json.loads((LOC / "_source.json").read_text(encoding="utf-8"))
    ids = {}
    for e in source:
        new = shown(e["key"])
        if new != e["key"]:
            ids[e["id"]] = fnv(new)
            e["id"] = ids[e["id"]]
        for k in ("key", "tr", "en"):
            e[k] = shown(e[k])
    assert len({e["id"] for e in source}) == len(source), "two texts have one id"
    result = {}
    for f in sorted(LOC.glob("*.json")):
        data = source if f.name == "_source.json" else {ids.get(k, k): shown(v) for k, v in json.loads(f.read_text(encoding="utf-8")).items()}
        end = "\n" if f.read_bytes().endswith(b"\n") else ""
        result[f] = json.dumps(data, ensure_ascii=False, indent=1) + end
    return result


def toml(text):
    lines = []
    for line in text.split("\n"):
        code, mark, comment = line.partition("#")
        lines.append(re.sub(r'^(name = ")rustyfiles', r"\1norvexfiles", code) + mark + comment)
    return "\n".join(lines)


def main():
    check = "--check" in sys.argv
    files = subprocess.run(["git", "ls-files", "crates"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True).stdout.split("\n")
    changed = {}
    for name in files:
        if name.startswith(SKIP) or not name.endswith((".rs", "/Cargo.toml")):
            continue
        p = ROOT / name
        old = p.read_bytes().decode("utf-8")
        new = toml(old) if name.endswith(".toml") else rust(name, old)
        if new != old:
            changed[p] = new
    for p, new in locales().items():
        if new.encode("utf-8") != p.read_bytes().replace(b"\r\n", b"\n"):
            changed[p] = new
    for p, new in changed.items():
        print(p.relative_to(ROOT).as_posix())
        if not check:
            p.write_bytes(new.encode("utf-8"))
    print(f"{len(changed)} files {'to change' if check else 'changed'}")
    theirs = [n for n in THEIRS if (ROOT / n).exists()]
    for name in theirs:
        print(f"{name} {'to remove' if check else 'removed'}")
        if not check:
            (ROOT / name).unlink()
    new = {f.name for f in (ROOT / ".github/workflows").glob("*.yml")} - {"norvex-release.yml"} - {pathlib.Path(n).name for n in THEIRS}
    if new:
        print(f"workflows nobody has looked at yet: {', '.join(sorted(new))}")
    sys.exit(1 if check and (changed or theirs or new) else 0)


if __name__ == "__main__":
    main()
