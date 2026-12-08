"""The binary a run uses to classify must not be changeable by another run: a build publishes an immutable, content-addressed copy under
a build lock, and every consumer uses that copy, never the shared target/ path that the next build overwrites."""
import fcntl, os, stat, tempfile, threading, time, unittest

import replay_lib


def write_executable(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as handle:
        handle.write(text)
    os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)


def read_text(path):
    with open(path) as handle:
        return handle.read()


class PublishedBinaries(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.store = os.path.join(self.tmp.name, "binaries")
        self.source = os.path.join(self.tmp.name, "target", "classic-parity")

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_published_copy_has_the_content_and_the_executable_bit_of_the_build(self):
        write_executable(self.source, "#!/bin/sh\necho v1\n")
        published = replay_lib.publish_binary(self.source, self.store)
        self.assertEqual(read_text(published), "#!/bin/sh\necho v1\n")
        self.assertTrue(os.access(published, os.X_OK))
        self.assertTrue(published.startswith(self.store))

    def test_a_later_build_that_overwrites_the_shared_path_cannot_change_the_copy_another_run_uses(self):
        write_executable(self.source, "#!/bin/sh\necho v1\n")
        first = replay_lib.publish_binary(self.source, self.store)
        write_executable(self.source, "#!/bin/sh\necho v2\n")          # a concurrent build replaces target/
        second = replay_lib.publish_binary(self.source, self.store)
        self.assertNotEqual(first, second)
        self.assertEqual(read_text(first), "#!/bin/sh\necho v1\n")      # the run that holds `first` still sees what it built
        self.assertEqual(read_text(second), "#!/bin/sh\necho v2\n")

    def test_publishing_the_same_content_again_gives_the_same_path_and_leaves_no_partial_file(self):
        write_executable(self.source, "#!/bin/sh\necho v1\n")
        first = replay_lib.publish_binary(self.source, self.store)
        again = replay_lib.publish_binary(self.source, self.store)
        self.assertEqual(first, again)
        leftovers = [name for _directory, _subdirs, names in os.walk(self.store) for name in names if name.endswith(".tmp")]
        self.assertEqual(leftovers, [])

    def test_only_the_newest_published_binaries_are_kept_and_the_one_just_published_is_never_removed(self):
        paths = []
        for version in range(6):
            write_executable(self.source, f"#!/bin/sh\necho v{version}\n")
            lease = replay_lib.publish_binary(self.source, self.store, keep=3)
            paths.append(str(lease))
            replay_lib.release_lease(lease)               # nobody uses it any more: only then does the limit apply to it
            time.sleep(0.02)
        self.assertTrue(os.path.exists(paths[-1]))
        self.assertEqual(len([name for name in os.listdir(self.store) if len(name) == 64]), 3)


class BuildLock(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.saved_root = replay_lib.ROOT
        replay_lib.ROOT = self.tmp.name

    def tearDown(self):
        replay_lib.ROOT = self.saved_root
        self.tmp.cleanup()

    def test_two_builds_of_one_checkout_never_overlap(self):
        order = []
        def build(label, hold):
            with replay_lib.build_lock():
                order.append(f"{label}-start")
                time.sleep(hold)
                order.append(f"{label}-end")
        first = threading.Thread(target=build, args=("a", 0.5))
        first.start()
        time.sleep(0.15)
        second = threading.Thread(target=build, args=("b", 0.0))
        second.start()
        first.join()
        second.join()
        self.assertEqual(order, ["a-start", "a-end", "b-start", "b-end"])


if __name__ == "__main__":
    unittest.main()
