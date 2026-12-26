import struct
import unittest

from tools.inspect_disc import parse_self, parse_sfo


class DiscHeaders(unittest.TestCase):
    def test_sfo_uses_offsets(self):
        header = struct.pack("<4s4I", b"\0PSF", 0x101, 36, 48, 1)
        entry = struct.pack("<HHIII", 1, 0x204, 10, 12, 4)
        data = header + entry + b"_TITLE_ID\0\0\0" + bytes(4) + b"TEST12345\0\0\0"
        self.assertEqual(parse_sfo(data), {"TITLE_ID": "TEST12345"})
        with self.assertRaises(ValueError):
            parse_sfo(data[:-4])

    def test_ppc64(self):
        data = bytearray(512)
        data[:4] = b"SCE\0"
        struct.pack_into(">QQ", data, 0x30, 128, 208)
        data[128:134] = b"\x7fELF\x02\x02"
        struct.pack_into(">HIQ", data, 128 + 18, 21, 1, 4096)
        struct.pack_into(">HH", data, 128 + 54, 56, 2)
        struct.pack_into(">II6Q", data, 208, 1, 5, 0, 8192, 0, 32, 64, 16)
        info = parse_self(data)
        self.assertEqual(info["e_entry"], "0x1000")
        self.assertEqual(info["load_segments"], [
            dict(address="0x2000", flags="0x5", file_bytes=32, memory_bytes=64)])
        with self.assertRaises(ValueError):
            parse_self(data[:300])

    def test_invalid_magic(self):
        for parse in (parse_sfo, parse_self):
            with self.assertRaises(ValueError):
                parse(bytes(128))

    def test_self_metadata_only(self):
        data = bytearray(640)
        data[:4] = b"SCE\0"
        struct.pack_into(">4Q", data, 0x30, 128, 192, 480, 384)
        data[128:134] = b"\x7fELF\x02\x02"
        struct.pack_into(">HIQ", data, 128 + 18, 21, 1, 0x4008)
        struct.pack_into(">4H", data, 128 + 54, 56, 3, 64, 2)
        struct.pack_into(">II6Q", data, 192, 1, 5, 0, 8192, 0, 32, 64, 16)
        struct.pack_into(">II6Q", data, 248, 7, 4, 0, 0x8000, 0, 8, 24, 8)
        struct.pack_into(">I", data, 304, 0x60000002)
        struct.pack_into(">Q", data, 384 + 24, 1)
        struct.pack_into(">II4Q", data, 544, 0, 1, 3, 0x4000, 0, 16)
        info = parse_self(data)
        self.assertEqual(info["entry_section"]["entry_offset"], 8)
        self.assertEqual(info["encrypted_loads"], [0])
        self.assertEqual(info["tls"]["memory_bytes"], 24)
        self.assertTrue(info["has_prx_param"])
        with self.assertRaises(ValueError):
            parse_self(data[:600])
