import org.intralink.android.AvcObservation;
import org.intralink.android.KeyframeProbe;
import org.intralink.android.CaptureProfiles;
import org.intralink.android.CaptureRun;
import org.intralink.android.CaptureSize;
import org.intralink.android.NativeDisplayObservation;
import org.intralink.android.ProjectionConsentGate;
import org.intralink.android.CanvasDeliveryGate;
import org.intralink.android.CanvasInputState;

/** Tests the actual compiled pure Kotlin capture policy; no Android API calls. */
class AndroidCaptureHostCheck {
    static void check(boolean value, String label) {
        if (!value) throw new AssertionError(label);
    }

    private static boolean input(CanvasInputState state, int seq, int tag, int flag, int a, int b) {
        // Deterministic character resolution tests the actual production
        // reducer; the real Android KeyCharacterMap remains a device gate.
        return state.apply(seq, tag, flag, a, b,
            (usage, shifted) -> usage == 4 ? (shifted ? 65 : 97) : 0);
    }

    private static void canvasPolicy() {
        var gate = new CanvasDeliveryGate();
        var old = gate.begin();
        check(gate.permits(old, 99, 100), "canvas live before deadline");
        check(!gate.permits(old, 100, 100), "canvas deadline is exclusive");
        var next = gate.begin();
        check(!gate.active(old) && gate.active(next), "canvas new approval invalidates old");
        gate.revoke(old);
        check(gate.active(next) && !gate.isCurrent(old), "stale canvas stop isolation");
        gate.stop();
        check(!gate.permits(next, 1, 2), "canvas local stop");
        var fresh = gate.begin();
        check(gate.active(fresh) && !gate.active(next), "canvas reapproval needs fresh ticket");

        var canvas = new CanvasInputState();
        check(!input(canvas, 1, 5, 0, 1, 2), "inactive movement rejected");
        check(!input(canvas, 1, 1, 0, 1, 0), "noncanonical activation rejected");
        check(input(canvas, 1, 1, 0, 0, 0), "activate");
        check(!input(canvas, 2, 1, 0, 0, 0), "duplicate activation");
        check(!input(canvas, 2, 5, 1, 1, 2), "noncanonical move");
        check(!input(canvas, 3, 5, 0, 1, 2), "sequence gap");
        check(input(canvas, 2, 5, 0, 65535, 0), "exact edge coordinates");
        check(!input(canvas, 2, 3, 0, 0, 0), "replay rejected");
        check(!input(canvas, 3, 6, 1, 50, 0), "unsupported HID usage");
        check(!input(canvas, 3, 6, 1, 4, 1), "noncanonical key field");
        check(input(canvas, 3, 6, 1, 225, 0), "shift down");
        check(input(canvas, 4, 6, 1, 4, 0), "shifted test character");
        check(!input(canvas, 5, 6, 1, 4, 0), "duplicate key down");
        check(input(canvas, 5, 6, 0, 4, 0), "key up");
        check(input(canvas, 6, 7, 1, 1, 0), "button down");
        check(input(canvas, 7, 8, 0, 3, 0), "vertical wheel");
        check(input(canvas, 8, 8, 1, 65534, 0), "horizontal wheel");
        check(!input(canvas, 9, 8, 1, 0, 0), "zero wheel rejected");
        var snapshot = canvas.snapshot();
        check(snapshot.getSequence() == 8 && snapshot.getX() == 65535 && snapshot.getY() == 0 &&
            snapshot.getMoves() == 1 && snapshot.getClicks() == 1 && snapshot.getText().equals("A") &&
            snapshot.getScroll() == 3 && snapshot.getHorizontalScroll() == -2 && snapshot.getHeld(),
            "canvas exact ordered app-only state");
        check(input(canvas, 9, 2, 0, 0, 0), "deactivate releases held state");
        check(!canvas.snapshot().getHeld() && !canvas.snapshot().getActive(), "release exact held state");
        check(input(canvas, 10, 3, 0, 0, 0), "inactive heartbeat");
        check(input(canvas, 11, 4, 0, 0, 0), "terminal End");
        check(!input(canvas, 12, 1, 0, 0, 0), "End cannot be rearmed");
        canvas.reset();
        check(canvas.snapshot().getSequence() == 0 && canvas.snapshot().getText().isEmpty() &&
            canvas.snapshot().getHorizontalScroll() == 0, "fresh approval resets canvas");
        check(input(canvas, 1, 1, 0, 0, 0), "fresh activate");
        check(input(canvas, 2, 6, 1, 224, 0) && input(canvas, 3, 6, 1, 4, 0),
            "local modifier chord processed");
        check(canvas.snapshot().getText().isEmpty(), "modifier chord never becomes text");
        canvas.release();
        check(!canvas.snapshot().getActive() && !canvas.snapshot().getHeld(), "local failure release");
    }

    private static void projectionConsentPolicy() {
        var gate = new ProjectionConsentGate();
        var first = gate.begin(100);
        check(first != null && gate.isAsking() && !gate.permitsStart(101),
              "projection requires OS result");
        check(gate.begin(101) == null, "one outstanding consent");
        check(gate.resolve(first + 1, true, 102) == ProjectionConsentGate.Decision.IGNORE &&
              gate.isAsking(), "unrelated result cannot consume pending consent");
        gate.clear();
        check(!gate.isAsking() && !gate.permitsStart(103), "cancel wipes local approval");
        var second = gate.begin(104);
        check(second != null && !second.equals(first), "retry never reuses request code");
        check(gate.resolve(first, true, 105) == ProjectionConsentGate.Decision.IGNORE &&
              gate.isAsking(), "stale approval cannot authorize retry");
        check(gate.resolve(second, false, 106) == ProjectionConsentGate.Decision.DENY &&
              !gate.permitsStart(107), "OS denial is terminal");
        var third = gate.begin(200);
        check(third != null && gate.resolve(third, true, 60200) ==
              ProjectionConsentGate.Decision.DENY, "exact deadline rejects grant");
        var recreated = new ProjectionConsentGate();
        var fourth = recreated.begin(300);
        check(fourth != null && fourth > third, "recreated Activity uses new request code");
        check(recreated.resolve(third, true, 301) == ProjectionConsentGate.Decision.IGNORE,
              "old Activity result cannot grant new one");
        check(recreated.resolve(fourth, true, 302) == ProjectionConsentGate.Decision.ACCEPT &&
              recreated.permitsStart(302), "current fresh OS grant");
        check(recreated.resolve(fourth, true, 303) == ProjectionConsentGate.Decision.IGNORE &&
              recreated.begin(303) == null, "duplicate callback and overlapping retry rejected");
        check(!recreated.permitsStart(60300), "grant also expires before service transfer");
        recreated.clear();
        var fifth = recreated.begin(70000);
        check(fifth != null && recreated.resolve(fifth, true, 69999) ==
              ProjectionConsentGate.Decision.DENY, "non-monotonic time rejected");
        // This isolated host JVM intentionally exhausts the process range.
        // A long-lived process must fail closed rather than recycle IDs.
        var last = fifth;
        for (int i = fifth + 1; i <= 0x7fff; i++) {
            var code = recreated.begin(80000);
            check(code != null && code == i && code > last, "strictly increasing consent code");
            last = code;
            recreated.clear();
        }
        check(recreated.begin(80000) == null &&
              !recreated.isAsking() && !recreated.permitsStart(80001),
              "consent code exhaustion fails closed");
    }

    public static void main(String[] args) {
        canvasPolicy();
        projectionConsentPolicy();
        var profiles = CaptureProfiles.INSTANCE;
        check(new CaptureSize(1920, 1080).equals(profiles.fit(3840, 2160, 1080, 1920, 2, 2)), "landscape");
        check(new CaptureSize(864, 1920).equals(profiles.fit(1080, 2400, 1080, 1920, 16, 16)), "portrait aligned");
        check(new CaptureSize(640, 480).equals(profiles.fit(640, 480, 1080, 1920, 2, 2)), "no upscale");
        check(profiles.fit(0, 480, 1080, 1920, 2, 2) == null, "zero width");
        check(profiles.fit(640, 480, 1080, 1920, 0, 2) == null, "invalid alignment");
        check(new CaptureSize(960, 540).equals(profiles.fit(1920, 1080, 540, 960, 2, 2)), "540p fallback");

        var reviewed = new NativeDisplayObservation(0, 1080, 2400, 400, 250, 0);
        check(reviewed.valid() && reviewed.matchesWindow(0, 1080, 2400, 400), "reviewed full display");
        check(!new NativeDisplayObservation(1, 1080, 2400, 400, 250, 0).valid(),
              "non-default display rejected");
        check(!new NativeDisplayObservation(0, 1080, 2400, 400, 251, 0).valid(),
              "inconsistent scale rejected");
        check(!new NativeDisplayObservation(0, 1080, 2400, 400, 250, 45).valid(),
              "unsupported rotation rejected");
        check(!new NativeDisplayObservation(0, 1, 2400, 400, 250, 0).valid(),
              "invalid geometry rejected");
        check(!reviewed.matchesWindow(null, 1080, 2400, 400), "missing display");
        check(!reviewed.matchesWindow(1, 1080, 2400, 400), "different monitor");
        check(!reviewed.matchesWindow(0, 1080, 2200, 400), "partial app window");
        check(!reviewed.matchesWindow(0, 2400, 1080, 400), "changed orientation");
        check(!reviewed.matchesWindow(0, 1080, 2400, 320), "changed density");
        check(!reviewed.equals(new NativeDisplayObservation(0, 1080, 2400, 400, 250, 180)),
              "rotation changes even if bounds stay constant");

        var gate = CaptureRun.INSTANCE;
        long first = gate.reserve();
        check(first > 0 && gate.reserve() == 0, "exclusive reservation");
        check(gate.claim(first) && !gate.claim(first), "single claim");
        gate.update(new CaptureRun.Snapshot(first, CaptureRun.Phase.STARTING, "test", 1920, 1080, 60, 1, 100, 10, new AvcObservation.Stats()));
        check(gate.snapshot().getPhase() == CaptureRun.Phase.RUNNING && gate.snapshot().getBuffers() == 1, "metrics");
        gate.cancel(first);
        gate.update(new CaptureRun.Snapshot(first, CaptureRun.Phase.RUNNING, "test", 1920, 1080, 60, 99, 100, 20, new AvcObservation.Stats()));
        check(!gate.active(first) && gate.snapshot().getBuffers() == 1, "stop blocks stale update");
        check(gate.reserve() == 0, "no overlapping cleanup");
        gate.finish(first, CaptureRun.Phase.STOPPED, null);
        long second = gate.reserve();
        check(second > first, "unique lease");
        gate.cancel(first);
        check(gate.active(second), "stale stop isolation");
        gate.cancel(second);
        check(!gate.claim(second), "cancel before claim");
        gate.finish(second, CaptureRun.Phase.STOPPED, null);
        var avc = new AvcObservation();
        avc.record((1 << 7) | (1 << 8), true, false, false, 0);
        avc.record(1 << 5, false, false, true, 10);
        avc.record(1 << 1, false, false, false, 20);
        check(!avc.canInspect(true), "partial frame not inspected");
        avc.record(-1, false, true, false, 30);
        check(!avc.canInspect(false), "continuation not inspected");
        avc.record(-1, false, false, false, 30);
        check(avc.canInspect(false), "continuation ends");
        avc.record(1 << 1, false, false, true, 20);
        avc.record(-1, false, false, false, 40);
        var stats = avc.snapshot();
        check(stats.getPictureBuffers() == 3 && stats.getIdrBuffers() == 1, "observed picture types");
        check(stats.getConfigBuffers() == 1 && stats.getParameterMask() == 384, "parameter observations");
        check(stats.getPartialBuffers() == 2 && stats.getUnparsedBuffers() == 1, "partial/invalid distinction");
        check(stats.getKeyFlagMismatches() == 1 && stats.getNonIncreasingPts() == 1, "key and timing observations");
        check(stats.getPtsSpanUs() == 10 && stats.getMinDeltaUs() == 10 && stats.getMaxDeltaUs() == 10,
              "PTS interval statistics exclude non-increasing timestamps");
        avc.record(1 << 1, false, false, false, 15);
        avc.record(1 << 1, false, false, false, 45);
        stats = avc.snapshot();
        check(stats.getNonIncreasingPts() == 2 && stats.getPtsSpanUs() == 35
              && stats.getMinDeltaUs() == 10 && stats.getMaxDeltaUs() == 25, "PTS high-water mark");
        var sync = new KeyframeProbe();
        sync.observe(32, true, 0, 0);
        sync.observe(2, false, 20, 1);
        check(!sync.ready(), "need two dependent pictures");
        sync.observe(2, false, 40, 2);
        check(sync.ready(), "ready for one sync request");
        sync.requested(3, true);
        sync.observe(32, true, 40, 4);
        check(sync.snapshot().getPhase() == KeyframeProbe.Phase.REQUESTED, "stale IDR ignored");
        sync.observe(2, false, 60, 5);
        sync.observe(32, true, 80, 6);
        check(sync.snapshot().getPhase() == KeyframeProbe.Phase.OBSERVED
            && sync.snapshot().getLatencyMs() == 3 && sync.snapshot().getPtsDeltaUs() == 40
            && sync.snapshot().getInterveningPictures() == 1 && !sync.ready(), "fresh IDR after request");
        var expired = new KeyframeProbe();
        expired.observe(32, true, 0, 0);
        expired.observe(2, false, 1, 1);
        expired.observe(2, false, 2, 2);
        expired.requested(3, true);
        expired.observe(32, true, 3, 2003);
        check(expired.snapshot().getPhase() == KeyframeProbe.Phase.EXPIRED, "deadline cannot be revived");
        System.out.println("Capture policy: geometry, native display review, lifecycle, app canvas, AVC and sync-frame observation checks PASSED (host JVM).");
    }
}
