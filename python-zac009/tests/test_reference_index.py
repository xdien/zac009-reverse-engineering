"""Tests for the shared machine-generated reference index.

Run from python-zac009/:  python3 -m unittest tests.test_reference_index -v
"""

import importlib.util
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
PKG = HERE.parents[1]
REPO = HERE.parents[2]
MOD_PATH = PKG / "tools" / "build_reference_index.py"


def load_module():
    spec = importlib.util.spec_from_file_location("build_reference_index", MOD_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class ReferenceIndexTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_module()
        cls.outputs, cls.idx, cls.tables, cls.manifest = cls.mod.build_all()
        cls.vectors = cls.tables["vectors"]
        cls.vmap = {v["vector_index"]: v for v in cls.vectors}
        cls.channels = cls.tables["channels"]
        cls.functions = {f["entry"]: f for f in cls.tables["functions"]}
        cls.peripherals = cls.tables["peripherals"]

    # ---- provenance/format ------------------------------------------------
    def test_inputs_pinned_and_counts(self):
        self.assertEqual(self.idx.listing_sha,
                         "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819")
        self.assertEqual(self.idx.flash_sha,
                         "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386")
        self.assertEqual(len(self.tables["functions"]), 341)
        self.assertEqual(len(self.tables["vectors"]), 59)
        self.assertEqual(len(self.channels), 3)
        self.assertTrue(self.manifest["schema"].startswith("zac009-shared-reference-index/"))

    def test_outputs_are_current_on_disk(self):
        self.assertEqual(self.mod.main(["--check"]), 0)

    def test_build_is_deterministic(self):
        outputs2, _, _, manifest2 = self.mod.build_all()
        self.assertEqual(set(self.outputs), set(outputs2))
        for name in self.outputs:
            self.assertEqual(self.outputs[name], outputs2[name], name)
        self.assertEqual(self.manifest, manifest2)

    def test_manifest_hashes_match_outputs(self):
        for name, meta in self.manifest["outputs"].items():
            self.assertIn(name, self.outputs)
            self.assertEqual(self.mod.sha256_bytes(self.outputs[name].encode("utf-8")),
                             meta["sha256"], name)

    # ---- vector tables ----------------------------------------------------
    def test_boot_vs_live_app_vector_table(self):
        v = self.vmap
        self.assertEqual(v[0]["boot_raw"], "0x20001088")
        self.assertEqual(v[1]["boot_raw"], "0x08000121")
        self.assertEqual(v[0]["app_raw"], "0x20001e10")
        self.assertEqual(v[1]["app_raw"], "0x08005101")
        # USART IRQ slots differ between boot copy @0x0 and live app table @0x5000
        self.assertEqual(v[53]["boot_raw"], "0x08002b2d")
        self.assertEqual(v[54]["boot_raw"], "0x08002b59")
        self.assertEqual(v[55]["boot_raw"], "0x0800013b")
        self.assertEqual(v[55]["boot_function"], "default_handler")
        self.assertEqual(v[53]["app_raw"], "0x08009c05")
        self.assertEqual(v[54]["app_raw"], "0x08009c31")
        self.assertEqual(v[55]["app_raw"], "0x08009cd9")
        self.assertEqual(v[55]["app_function"], "app_vector_55")

    def test_exti_and_timer_vector_slots(self):
        v = self.vmap
        self.assertEqual((v[22]["app_raw"], v[22]["label"]), ("0x080061e1", "EXTI0"))
        self.assertEqual((v[23]["app_raw"], v[23]["label"]), ("0x0800628d", "EXTI1"))
        self.assertEqual((v[24]["app_raw"], v[24]["label"]), ("0x08006321", "EXTI2"))
        self.assertEqual((v[26]["app_raw"], v[26]["label"]), ("0x0800638d", "EXTI4"))
        self.assertEqual((v[39]["app_raw"], v[39]["label"]), ("0x080063f9", "EXTI9_5"))
        self.assertEqual((v[56]["app_raw"], v[56]["label"]), ("0x0800624d", "EXTI15_10"))
        self.assertEqual((v[44]["app_raw"], v[44]["label"]), ("0x08009559", "TIM2"))
        self.assertEqual((v[15]["app_raw"], v[15]["label"]), ("0x08007ff1", "SysTick"))

    def test_vtor_write_path(self):
        self.assertEqual(self.idx.u32(0x08007A50), 0x1FFFFF80)
        self.assertEqual(self.idx.u32(0x08007A54), 0xE000ED08)
        self.assertEqual(((0x5000 & 0x1FFFFF80) | 0x08000000), 0x08005000)
        self.idx.check_row("0800c1f4", "0800c1ec", "bl 0x08007a44", "08007a44:UNCONDITIONAL_CALL")
        self.idx.check_row("08007a4c", "08007a44", "str r1,[r0,#0x0]", "e000ed08:WRITE")

    # ---- FUN_08007d78 channel map ----------------------------------------
    def test_channel_map_complete(self):
        self.assertEqual([c["channel"] for c in self.channels], [0, 2, 6])
        got = {c["channel"]: (c["callsite"], c["caller_entry"], c["param_r1_instruction"])
               for c in self.channels}
        self.assertEqual(got[0], ("080061b6", "08006198", "movs r1,#0x0"))
        self.assertEqual(got[2], ("08009c24", "08009c04", "movs r1,#0x2"))
        self.assertEqual(got[6], ("08009cf8", "08009cd8", "movs r1,#0x6"))
        self.assertIn("FUN_08007d78(uVar2,6);", self.channels[2]["decompiled_call_text"])
        self.assertEqual(
            self.functions["08007d78"]["caller_function_entries"],
            "08006198;08009c04;08009cd8")

    def test_usart2_is_not_a_channel_caller(self):
        # app_vector_54 owns the 7F 7F 7F frame parser and never calls FUN_08007d78
        self.assertNotIn("08007d78", self.functions["08009c30"]["callees_direct"])
        self.idx.check_row("08009cae", "08009c30", "cmp r2,#0x7f", "")
        self.idx.check_row("08009c8c", "08009c30", "orr r1,r1,#0x2", "")

    def test_fun_state_object_and_gate(self):
        self.assertEqual(self.idx.fun_state_base, 0x2000015E)
        self.assertEqual(self.idx.fun_bufs, {
            "DAT_08007e68": 0x2000015E, "DAT_08007e6c": 0x200007D2,
            "DAT_08007e70": 0x200003F2, "DAT_08007e74": 0x20000227,
        })
        self.idx.check_row("08007d82", "08007d78", "ldrb r3,[r2,#0x12]", "20000170:READ")
        self.idx.check_row("08007d86", "08007d78", "bne 0x08007dc6", "08007dc6:CONDITIONAL_JUMP")
        self.idx.check_row("08007e58", "08007d78", "cmp r1,#0x2", "")

    # ---- USART3 RX settlement --------------------------------------------
    def test_usart3_rx_chain(self):
        self.assertEqual(self.idx.u32(0x08009D00), 0x40004800)
        self.assertEqual(self.idx.u32(0x08009C00), 0x40004800)
        self.idx.check_row("08009ce0", "08009cd8", "mov r0,r4", "40004800:PARAM")
        self.idx.check_row("08009cf6", "08009cd8", "movs r1,#0x6", "")
        self.idx.check_row("08009cf8", "08009cd8", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL")
        self.idx.check_row("08009b84", "08009ab8", "mov r0,r5", "40004800:PARAM")
        self.idx.check_row("08009b86", "08009ab8", "bl 0x08009d6a", "08009d6a:UNCONDITIONAL_CALL")
        self.idx.check_row("08009bd2", "08009ab8", "movs r0,#0x27", "")
        self.idx.check_row("08009be6", "08009ab8", "bl 0x080079cc", "080079cc:UNCONDITIONAL_CALL")
        self.assertEqual(self.functions["08009cd8"]["peripheral_bases"], "USART3@40004800")

    def test_usart3_assertion_rows_present(self):
        ids = {a["ref_id"] for a in self.idx.assertions}
        for i in range(1, 10):
            self.assertIn(f"U3-{i:02d}", ids)

    # ---- peripheral map and closure --------------------------------------
    def test_exti_register_closure(self):
        exti = [p for p in self.peripherals if p["peripheral"] == "EXTI"]
        addrs = {p["address"]: p["access_kinds"] for p in exti}
        self.assertEqual(addrs, {"0x40010400": "READ", "0x40010414": "READ,WRITE"})

    def test_usart_bases_and_functions(self):
        usart3 = next(p for p in self.peripherals if p["address"] == "0x40004800")
        self.assertEqual(usart3["access_kinds"], "PARAM")
        self.assertEqual(set(usart3["function_entries"].split(";")),
                         {"08009a90", "08009ab8", "08009cd8"})
        usart2 = next(p for p in self.peripherals if p["address"] == "0x40004400")
        self.assertIn("08009c30", usart2["function_entries"].split(";"))
        usart1 = next(p for p in self.peripherals if p["address"] == "0x40013800")
        self.assertIn("08009c04", usart1["function_entries"].split(";"))

    def test_bitband_alias_resolution(self):
        bb = [p for p in self.peripherals if p["category"] == "bitband-alias"]
        self.assertEqual({p["address"] for p in bb}, {"0x424200d8"})
        d = {p["address"]: p["note"] for p in bb}
        self.assertIn("RCC_CFGR", d["0x424200d8"])
        self.assertIn("USBPRE", d["0x424200d8"])

    def test_brief_corrections_present(self):
        ids = {a["ref_id"] for a in self.idx.assertions}
        for i in range(1, 6):
            self.assertIn(f"C-{i:02d}", ids)
        self.assertEqual(self.vmap[26]["app_raw"], "0x0800638d")
        self.assertEqual(self.vmap[39]["app_raw"], "0x080063f9")
        self.idx.check_decomp("0800638c", "FUN_08006434(0x10);")
        self.idx.check_decomp("080063f8", "FUN_08006434(0x20);")

    def test_function_index_shape(self):
        required = set(self.mod.FUNCTION_FIELDS)
        for entry, f in self.functions.items():
            self.assertEqual(set(f.keys()), required, entry)
            self.assertEqual(f["ref_id"], f"F-{entry}")
            self.assertTrue(f["name"], entry)
        # every direct caller entry resolves to an indexed function
        for f in self.tables["functions"]:
            for ce in f["caller_function_entries"].split(";"):
                if ce:
                    self.assertIn(ce, self.functions, f["entry"])

    def test_generated_docs_not_empty(self):
        for name in ("reference-index.md", "reference-index-manifest.json",
                     "reference-index-functions.csv", "reference-index-call-edges.csv",
                     "reference-index-peripherals.csv", "reference-index-vectors.csv",
                     "reference-index-fun-08007d78-channels.csv"):
            self.assertIn(name, self.outputs)
            self.assertGreater(len(self.outputs[name]), 100, name)
        md = self.outputs["reference-index.md"]
        for needle in ("boot copy at 0x0", "live VTOR app table at 0x5000",
                       "USART3 RX contradiction", "FUN_08007d78"):
            self.assertIn(needle, md)


if __name__ == "__main__":
    unittest.main()
