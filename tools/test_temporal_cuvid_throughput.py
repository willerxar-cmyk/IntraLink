import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import temporal_cuvid_throughput as t


class ThroughputTests(unittest.TestCase):
    def test_exact_final_progress(self):
        self.assertEqual(t.progress_frames("frame=50\nprogress=continue\nframe=120\nprogress=end\n",120),120)
        for text in ["frame=119\nprogress=end\n","frame=120\nprogress=continue\n",
                     "frame=120\nprogress=end\nframe=120\nprogress=end\n"]:
            with self.assertRaises(ValueError):
                t.progress_frames(text,120)

    def test_profile_requires_identity_full_range_rgb(self):
        valid={"codec_name":"hevc","profile":"Rext","width":1920,"height":1080,
               "pix_fmt":"gbrp","color_space":"gbr","color_range":"pc"}
        t.check_profile(valid)
        for k,v in [("profile","Main"),("pix_fmt","yuv420p"),("color_space","bt709"),("color_range","tv"),("width",3840)]:
            with self.assertRaises(ValueError):
                t.check_profile(valid | {k:v})


if __name__=="__main__":
    unittest.main()
