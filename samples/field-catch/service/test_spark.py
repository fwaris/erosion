"""Exercise the Field Catch rules on a local Firebase Database emulator."""
import base64
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import time
import unittest
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import Request, urlopen


def encode(obj):
    return base64.urlsafe_b64encode(json.dumps(obj).encode()).decode().rstrip("=")


def emulator_token(uid):
    now = int(time.time())
    claims = dict(iss="https://securetoken.google.com/demo-field-catch",
                  aud="demo-field-catch", iat=now, exp=now + 3600, auth_time=now,
                  sub=uid, user_id=uid, firebase=dict(identities={}, sign_in_provider="anonymous"))
    return f"{encode({'alg': 'none', 'typ': 'JWT'})}.{encode(claims)}."


def request(path, method="GET", uid=None, body=None, admin=False):
    query = {"ns": "demo-field-catch"}
    if uid:
        query["auth"] = emulator_token(uid)
    headers = {"Content-Type": "application/json"}
    if admin:
        headers["Authorization"] = "Bearer owner"
    port = int(os.environ.get("FIELD_CATCH_DATABASE_TEST_PORT", 9198))
    req = Request(f"http://127.0.0.1:{port}/{path}.json?{urlencode(query)}",
                  data=json.dumps(body).encode() if body is not None else None,
                  method=method, headers=headers)
    try:
        response = urlopen(req, timeout=10)
    except HTTPError as error:
        response = error
    with response:
        return response.status, json.load(response)


class SparkRules(unittest.TestCase):
    def expect(self, status, path, **kwargs):
        actual, body = request(path, **kwargs)
        self.assertEqual(actual, status, (path, body))
        return body

    def test_room_and_signals(self):
        rules = json.loads(Path(__file__).with_name("database.rules.json").read_text())
        self.expect(200, ".settings/rules", method="PUT", admin=True, body=rules)
        self.expect(200, "", method="DELETE", admin=True)
        room = "fields/ABCD2345"
        create = dict(host="host", expires=int(time.time() * 1000) + 3600000)
        self.expect(401, room, method="PUT", uid="host", body=dict(create, guest="host"))
        self.expect(200, room, method="PUT", uid="host", body=create)
        self.expect(401, room, method="PUT", uid="host", body=create)
        self.expect(401, "fields", uid="host")
        self.expect(401, room, uid="stranger")
        self.expect(401, "fields/ABCD2346/guest", method="PUT", uid="g1", body="g1")

        def claim(uid):
            return request(f"{room}/guest", method="PUT", uid=uid, body=uid)[0]

        guests = ["g1", "g2"]
        with ThreadPoolExecutor(2) as executor:
            statuses = list(executor.map(claim, guests))
        self.assertEqual(sorted(statuses), [200, 401])
        guest, loser = guests[statuses.index(200)], guests[statuses.index(401)]
        offer = dict(type="offer", body="offer SDP")
        for status, slot, sender in [(200, "host_signals/s001", "host"),
                                     (401, "host_signals/s001", "host"),
                                     (401, "host_signals/s002", guest),
                                     (401, "host_signals/s130", "host"),
                                     (401, "guest_signals/s001", guest)]:
            self.expect(status, f"{room}/{slot}", method="PUT", uid=sender, body=offer)
        self.expect(200, f"{room}/guest_signals/s001", method="PUT", uid=guest,
                    body=dict(type="answer", body="answer SDP"))
        self.assertEqual(self.expect(200, room, uid=guest)["host_signals"]["s001"]["type"], "offer")
        self.expect(401, room, uid=loser)
        self.expect(401, room, uid="host", method="DELETE")
        self.expect(200, f"{room}/expires", admin=True, method="PUT", body=1)
        self.expect(401, room, uid=guest)
        self.expect(401, f"{room}/guest_signals/s002", method="PUT", uid=guest,
                    body=dict(type="candidate", body="candidate"))
        self.expect(200, room, uid="host", method="DELETE")


if __name__ == "__main__":
    unittest.main()
