"""OS launch targets are constants. User text is only ever a search parameter."""
import os
from pathlib import Path
import subprocess
import sys
import webbrowser
from urllib.parse import urlencode
import shutil

SITES = {
    "amazon": ("Amazon", "https://www.amazon.com/s", "k"),
    "youtube": ("YouTube", "https://www.youtube.com/results", "search_query"),
    "wikipedia": ("Wikipedia", "https://en.wikipedia.org/w/index.php", "search"),
    "google": ("Google", "https://www.google.com/search", "q"),
    "maps": ("Google Maps", "https://www.google.com/maps/search/?api=1", "query")
}


def search_url(site,query):
    _,url,param = SITES[site]
    return url+("&" if "?" in url else "?")+urlencode({param:query})


def launch(app):
    if app=="browser":
        return webbrowser.open_new_tab("about:blank")
    if app in ("file manager","downloads folder"):
        path = Path.home()
        if app=="downloads folder":
            path = path/"Downloads"
        if not path.is_dir():
            raise ValueError("Could not find your Downloads folder.")
        if sys.platform=="win32":
            os.startfile(str(path))
            return True
        args = ["open" if sys.platform=="darwin" else "xdg-open",str(path)]
    elif sys.platform=="win32":
        args = [{"calculator":"calc.exe","text editor":"notepad.exe"}[app]]
    elif sys.platform=="darwin":
        args = ["open","-a",{"calculator":"Calculator","text editor":"TextEdit"}[app]]
    else:
        choices = {"calculator":["gnome-calculator","mate-calc","kcalc","galculator","xcalc"],
                   "text editor":["xed","gnome-text-editor","gedit","kate","mousepad","leafpad"]}[app]
        executable = next((shutil.which(name) for name in choices if shutil.which(name)),None)
        if not executable:
            raise ValueError("I couldn't find a supported "+app+".")
        args = [executable]
    env = os.environ.copy()
    if getattr(sys,"frozen",False) and sys.platform.startswith("linux"):
        env["LD_LIBRARY_PATH"] = env.get("LD_LIBRARY_PATH_ORIG","")
    subprocess.Popen(args,env=env,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    return True
