/** A stand-in for `RTCPeerConnection`: it remembers what it was told and plays nothing. */
export class FakeRtc {
  static made: FakeRtc[] = [];
  connectionState = "new";
  iceConnectionState = "new";
  closed = false;
  remote: RTCSessionDescriptionInit | null = null;
  ontrack: ((e: unknown) => void) | null = null;
  onconnectionstatechange: (() => void) | null = null;
  oniceconnectionstatechange: (() => void) | null = null;
  constructor() {
    FakeRtc.made.push(this);
  }
  addTransceiver() {}
  createOffer = async () => ({ type: "offer", sdp: "offer-sdp" });
  setLocalDescription = async () => undefined;
  setRemoteDescription = async (d: RTCSessionDescriptionInit) => {
    this.remote = d;
  };
  /** Pictures decoded so far. */
  frames = 0;
  getStats = async () =>
    new Map([["v", { type: "inbound-rtp", framesDecoded: this.frames }]]);
  close() {
    this.closed = true;
  }
}
