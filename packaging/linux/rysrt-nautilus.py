"""Optional GNOME Files (Nautilus) extension for RySRT."""
import subprocess
from urllib.parse import unquote, urlparse
from gi.repository import GObject, Nautilus

MEDIA_PREFIXES = ("video/", "audio/")


class RySRTMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    def _local_paths(self, files):
        paths = []
        for f in files:
            uri = f.get_uri()
            if uri.startswith("file://"):
                paths.append(unquote(urlparse(uri).path))
        return paths

    def _run(self, _menu, args):
        subprocess.Popen(["rysrt"] + args)

    def get_file_items(self, files):
        if not files or not any(f.get_mime_type().startswith(MEDIA_PREFIXES) for f in files):
            return []
        paths = self._local_paths(files)
        if not paths:
            return []
        top = Nautilus.MenuItem(name="RySRT::Top", label="RySRT", tip="RySRT subtitle actions")
        sub = Nautilus.Menu()
        top.set_submenu(sub)

        a1 = Nautilus.MenuItem(name="RySRT::Gen", label="Generate subtitles")
        a1.connect("activate", self._run, ["generate", *paths, "--compact"])
        sub.append_item(a1)

        a2 = Nautilus.MenuItem(name="RySRT::GenFa", label="Generate Persian subtitles")
        a2.connect("activate", self._run, ["generate", *paths, "--language", "fa", "--compact"])
        sub.append_item(a2)

        a3 = Nautilus.MenuItem(name="RySRT::Open", label="Open in RySRT")
        a3.connect("activate", self._run, paths)
        sub.append_item(a3)
        return [top]
