"""Bytes and time of three visits to the app through a hub: load.py <repo root>, with `yajna` and
the check's own modules on their paths; one JSON line a visit."""
import asyncio, json, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, f"{sys.argv[1]}/tools/yajna-serve/web/check")
source = Path(sys.path[0], "screens.py").read_text().replace("sys.exit(asyncio.run(main()))", "")
exec(source)

async def visit(page, cdp, go, words):
    got = {"bytes": 0, "requests": 0}
    def loaded(e): got["bytes"] += e["encodedDataLength"]; got["requests"] += 1
    cdp.on("Network.loadingFinished", loaded)
    began = time.time()
    await go()
    await page.get_by_text(words).first.wait_for()
    ms = round((time.time() - began) * 1000)
    await page.wait_for_timeout(1500)
    cdp.remove_listener("Network.loadingFinished", loaded)
    return {**got, "ms": ms}

async def main():
    with tempfile.TemporaryDirectory(prefix="yajna-load-") as tmp:
        nb = Notebook(Path(tmp).resolve()).build()
        other = Notebook(Path(tmp).resolve()); other.root = Path(tmp).resolve() / "second"
        other.root.mkdir(); other.git("init", "-q", "-b", "main"); other.run("init", "lab", "--author", "ada"); other.run("new", "project", "Second project"); other.commit("x")
        servers, urls = serve(nb)
        try:
            async with async_playwright() as p:
                browser = await p.chromium.launch()
                for n in range(3):
                    context = await browser.new_context()
                    first = await context.new_page(); await first.goto("about:blank")
                    # the hub's cookie, without loading the app
                    await context.request.get(urls["hub"])
                    at = urls["hub"].partition("?")[0] + "m/bench1/n/"
                    page = await context.new_page()
                    cdp = await context.new_cdp_session(page)
                    await cdp.send("Network.enable")
                    await cdp.send("Network.emulateNetworkConditions", {"offline": False, "latency": 180, "downloadThroughput": 880_000, "uploadThroughput": 880_000})
                    for name, go, words in [
                        ("first", lambda: page.goto(f"{at}mylab/", wait_until="commit"), "Yeast heat shock"),
                        ("reload", lambda: page.reload(wait_until="commit"), "Yeast heat shock"),
                        ("other notebook", lambda: page.goto(f"{at}second/", wait_until="commit"), "Second project"),
                    ]:
                        print(json.dumps({"visit": name, **await visit(page, cdp, go, words)}), flush=True)
                    await context.close()
                await browser.close()
        finally:
            for s in servers: s.stop()

asyncio.run(main())
