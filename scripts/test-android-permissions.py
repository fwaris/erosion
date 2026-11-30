"""Verify release failure paths on a dedicated API 35 test emulator without enrolled biometrics."""
from android_test_ui import click, find, shell

gallery="study.samples.gallery"
activity="/dev.erosion.host.ErosionActivity"


def launch(app):
    shell("am","force-stop",app)
    shell("am","start","-W","-f","0x10008000","-n",app+activity)


launch(gallery)
click("Device utilities",scroll=True)
click("Save sample",scroll=True)
find("Sample saved.",scroll=True)
launch(gallery)
click("Device utilities",scroll=True)
click("Read sample",scroll=True)
find("Stored value: Gallery sample",scroll=True)
click("Delete sample",scroll=True)
find("Sample deleted.",scroll=True)
click("Save with authentication",scroll=True)
find("Unavailable on this device.",scroll=True)
click("Read sample",scroll=True)
find("No stored value returned.",scroll=True)
print("Verified secure-store restart and unavailable protected storage",flush=True)
