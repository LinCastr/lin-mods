"""The half of the plugin that runs outside of Steam's window: it asks linmods, by its command line."""

import asyncio
import json
import os
import shlex

import decky

HOME = decky.DECKY_USER_HOME
# Reading the mods of a big game in a memory card takes some seconds, and turning one of them on may copy files.
PATIENCE = 180


def program():
    """Where linmods is. The entry that it keeps in the applications menu says it."""
    entry = os.path.join(HOME, ".local/share/applications/linmods.desktop")
    try:
        with open(entry, encoding="utf-8") as f:
            line = next(line for line in f if line.startswith("Exec="))
        places = shlex.split(line.removeprefix("Exec="))[:1]
    except (OSError, StopIteration, ValueError):
        places = []
    places += [os.path.join(HOME, ".local/bin/linmods"), "/usr/bin/linmods"]
    return next((p for p in places if os.path.isfile(p) and os.access(p, os.X_OK)), None)


def environment():
    # Decky's own libraries aren't for other programs.
    env = {k: v for k, v in os.environ.items() if k not in ("LD_LIBRARY_PATH", "LD_PRELOAD", "PYTHONHOME", "PYTHONPATH")}
    return env | {"HOME": HOME}


async def ask(*args):
    """What the app prints, or {"error": why}."""
    exe = program()
    if exe is None:
        return {"error": "missing"}
    run = await asyncio.create_subprocess_exec(exe, *args, stdin=asyncio.subprocess.DEVNULL, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE, env=environment())
    try:
        out, err = await asyncio.wait_for(run.communicate(), PATIENCE)
    except asyncio.TimeoutError:
        run.kill()
        await run.wait()
        return {"error": "linmods took too long to answer"}
    if run.returncode != 0:
        return {"error": err.decode(errors="replace").strip().removeprefix("error: ") or f"exit {run.returncode}"}
    return {"text": out.decode(errors="replace")}


async def lists(*args):
    said = await ask("--json", *args)
    return said if "error" in said else {"list": json.loads(said["text"])}


class Plugin:
    async def games(self):
        return await lists("games")

    async def game(self, appid):
        """The profiles and the mods of a game."""
        profiles, mods = await asyncio.gather(lists("profiles", str(int(appid))), lists("mods", str(int(appid))))
        error = profiles.get("error") or mods.get("error")
        return {"error": error} if error else {"profiles": profiles["list"], "mods": mods["list"]}

    async def use(self, appid, profile):
        return await ask("profiles", str(int(appid)), "use", profile)

    async def turn(self, appid, mod, on):
        return await ask("enable" if on else "disable", str(int(appid)), mod)
