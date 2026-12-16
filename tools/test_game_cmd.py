"""Tests for tools/game_cmd.py (HM-346): reading the game's answers and the moves."""
import math
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_cmd as g  # noqa: E402


class GameCmd(unittest.TestCase):
    def test_getpos(self):
        lines = ["junk", "setpos 1.5 -2.0 3.25;setang 10.0 -90.0 0.0"]
        self.assertEqual(g.parse_getpos(lines), (1.5, -2.0, 3.25, 10.0, -90.0, 0.0))
        self.assertEqual(g.parse_getpos(["setpos_exact 1 2 3; setang_exact 0 45 0"]),
                         (1.0, 2.0, 3.0, 0.0, 45.0, 0.0))
        self.assertIsNone(g.parse_getpos(["nothing here"]))

    def test_avatars(self):
        lines = [
            "HLAMP 3 AVATAR slot=1 name=claude ok=1 head=100.00,200.00,64.00,0.00,90.00,0.00 left=none right=none",
            "HLAMP 3 AVATAR slot=2 name=b ok=1 head=none left=none right=none",
            "HLAMP 3 DUMP count=2",
        ]
        self.assertEqual(g.parse_avatars(lines), {1: (100.0, 200.0, 64.0, 0.0, 90.0, 0.0)})

    def test_goto_stands_in_front_and_faces_them(self):
        head = (0.0, 0.0, 64.0, 0.0, 90.0, 0.0)  # looking along +y
        feet, view = g.in_front_of(head, 80)
        self.assertAlmostEqual(feet[0], 0.0, places=6)
        self.assertAlmostEqual(feet[1], 80.0, places=6)
        self.assertAlmostEqual(feet[2], 0.0, places=6)
        self.assertAlmostEqual(view[1], -90.0, places=6)  # looking back along -y
        self.assertAlmostEqual(view[0], 0.0, places=6)

    def test_look_at_pitch_down_is_positive(self):
        pitch, yaw = g.look_at((0, 0, 100), (100, 0, 0))
        self.assertAlmostEqual(pitch, 45.0)
        self.assertAlmostEqual(yaw, 0.0)

    def test_move_along_the_view(self):
        to = g.moved((0, 0, 0), (0, 90), 10, 0, 0)
        self.assertAlmostEqual(to[0], 0.0, places=6)
        self.assertAlmostEqual(to[1], 10.0, places=6)
        to = g.moved((0, 0, 0), (0, 0), 0, 5, 2)  # right of +x is -y
        self.assertTrue(math.isclose(to[1], -5.0) and to[2] == 2)

    def test_setpos_line_turns_cheats_on(self):
        self.assertEqual(g.setpos_line((1, 2, 3), (4, 5)),
                         "sv_cheats 1;setpos 1.0 2.0 3.0;setang 4.0 5.0 0")


if __name__ == "__main__":
    unittest.main()
