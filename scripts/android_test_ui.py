"""Shared UI driver for dedicated Android emulator acceptance tests."""
import argparse
import re
import subprocess
import time
from xml.etree import ElementTree

parser = argparse.ArgumentParser()
parser.add_argument("--serial", required=True)
parser.add_argument("--adb", default="adb")
args = parser.parse_args()
adb = [args.adb, "-s", args.serial]


def shell(*command):
    return subprocess.check_output(adb + ["shell", *command], encoding="utf-8").strip()


def nodes():
    shell("uiautomator", "dump", "/data/local/tmp/attachments.xml")
    return [n.attrib for n in ElementTree.fromstring(shell("cat", "/data/local/tmp/attachments.xml")).iter("node")]


def find(label, *, scroll=False):
    for attempt in range(6):
        visible = nodes()
        for node in visible:
            if label.casefold() in (node["text"].casefold(), node["content-desc"].casefold(), node["resource-id"].casefold()):
                return node
        if scroll and attempt == 1:
            w, h = map(int, re.findall(r"(\d+)x(\d+)", shell("wm", "size"))[-1])
            shell("input", "swipe", str(w//2), str(3*h//4), str(w//2), str(h//3), "300")
    raise AssertionError((label, [(n["text"],n["content-desc"]) for n in visible]))


def tap(node):
    x, y, r, b = map(int, re.findall(r"\d+", node["bounds"]))
    shell("input", "tap", str((x+r)//2), str((y+b)//2))


def click(label, **kw):
    tap(find(label, **kw))
