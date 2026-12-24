# Project media and Assets folders

Save a new Symphos project under a chosen name. A project named `Show` is stored as a regular folder you can rename, copy to another computer, or archive together.

```text
Show/
  Show.symphos.json
  Show.symphos.json.previous.json   # after a changed save
  Assets/
    <asset-id>-background.png
    <asset-id>-clip.mov
```

Open the folder or its `.symphos.json` document. Save writes the current scenes, all retained settings, routing and macro mappings. Save As copies the referenced media into the new project's Assets directory. Existing standalone project JSON files can still be opened and saved at their original paths. An older embedded texture or image remains readable and is mirrored into Assets on save using the stored PNG or texture bytes.

File → Open Recent lists recently opened and saved documents locally. Each
changed explicit save preserves the previous valid document alongside the current
one. The two revisions share the Assets directory and remain portable together.
Use **File → Recover Previous Save** to recover a revision;
it opens as an unsaved copy, with a suggested recovery name. Automatic workspace
recovery continues separately, including changes made since the last explicit
save.

You can copy additional media files directly into Assets before opening a project. Symphos discovers supported file types in that folder on open and includes them in the Media browser. It discovers manually added files only when the folder contains one Symphos JSON document, including renamed project folders. Save records their media identities. Discovery skips symbolic links and generated file copies that are already managed by Symphos.

Importing media streams original bytes to the local Symphos media cache. The source file can then be moved or deleted. This also lets a new, unsaved project retain its imports across workspace recovery. A saved project holds its own copy independent of that cache. Media remains in the project library when scenes are removed or a visualizer is replaced. Image and video pane settings retain stable references across scene changes. A missing file is represented by its saved reference and can be restored by reimporting an identical original.

On macOS, image panes support PNG, JPEG, BMP, HEIC, TIFF and WebP using native or bundled decoders. Video panes use AVFoundation for compatible movie files and support animated GIF playback. The library can also retain original texture and audio files for later use. Audio track playback and routing from media files are planned.

For portability, project JSON stores a media identity, original sanitized filename, media kind, and byte length. Filenames in Assets contain the stable content identity so two different sources sharing a filename can coexist. Symphos streams file copies through temporary files and publishes complete assets before saving the document. On APFS it uses copy-on-write clones for already verified media when available. Ordinary saves skip unchanged media using a bounded verification cache, and altered files are checked before reuse. Unsafe names and symlinks are rejected. The asset store accepts file metadata for image, video, audio, and texture types; individual visualizers and platform decoders determine playback support.

For backup or transfer, copy the entire project folder, including Assets. Copying only the JSON preserves the creative parameters and asset references. To recover media from another machine, copy the corresponding Assets folder alongside the JSON.

## Image and video panes

Open **Media** from the left toolbar and choose **Import media…**. Recent assets
show a thumbnail when the decoder can read them. Drag an image or movie into the
middle of a pane to replace it, or drag it to an edge to split the canvas. You
can also double-click a media item or choose **Add selected to canvas**. The new
component participates in the Mixer and Master output automatically.

The Video inspector has Play/Pause, Restart, Stop, a position scrubber, speed
(0.05×–4×), reverse, trim-in and trim-out percentages, and repeat modes Once,
Loop and Ping-pong. Appearance controls include Fit/Fill/Stretch, zoom, X/Y
position, rotation, flip, and opacity. Framing and speed are available to macros.
The Image component shares the same framing controls. The source picker can
replace or remove the displayed asset while retaining the library import.

Playback uses one decoder worker per active video instance and retains the
latest frame. The editor, audience monitor and recorder can share that playback
position. Missing or unsupported files appear in the inspector with a retry
control. On macOS, media frames are limited to a 4096-pixel maximum edge.
Video sound is currently muted. Live input continues to supply audio for
analysis and recording; routed audio-file tracks are a future milestone.
