# Golden vectors

Binary messages encoded by `protoc` itself, independently of any of our code. The Kotlin and Swift tests each decode them and check the same fields, so both apps provably agree on the wire format. The Files ones are decoded by the core's tests too.

Regenerate one after editing its `.txtpb`:

```bash
protoc -I protocol --encode=seam.v1.Inner seam/v1/payload.proto < protocol/testdata/inner_clipboard.txtpb > protocol/testdata/inner_clipboard.bin
```

| Vector | Message | Schema |
|---|---|---|
| `inner_clipboard` | `seam.v1.Inner` | `seam/v1/payload.proto` |
| `inner_folder_page` | `seam.v1.Inner` | `seam/v1/payload.proto` |
| `client_frame_file_chunk` | `seam.v1.ClientFrame` | `seam/v1/relay.proto` |
