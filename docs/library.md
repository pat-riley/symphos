# Symphos Browser

Open or close the browser with the top-left sidebar icon. Press **⌘F** on macOS or **Ctrl+F** elsewhere to focus search. Search filters the current section by name and includes preset notes. Changing sections clears the filter.

## Play an instrument

- In **Visualizers**, click an instrument to expand its presets. Double-click the instrument itself to add its starting look.
- Double-click a preset to create an independent pane, even if another pane already uses that visualizer. Drag to an edge to split or onto a pane's center to replace it.
- Select a pane and click the disk in the browser to save a named preset with an optional note. Each save creates another entry. **All Presets** lists factory and saved presets by instrument.
- The browser arrows audition presets on the selected pane. Click the name between the arrows and the disk to find the instrument in the list. Right-click a preset to replace the selected pane, export a copy or manage a personal save.
- **Gradients** opens the palette and swatch editor. **Mixer** handles layer order, blending and transforms. **Scenes** still recalls a whole performance.

## Organize a set

Right-click an instrument, preset or imported media file to toggle a collection. An item can belong to multiple colors. Right-click a collection name to rename it. Red starts with your existing favorites. Collections and their labels are local to this installation.

**Media** combines project assets and shared files. Use **Import media…** to copy an image, movie or audio file to the shared library. **User Library** lists your saved presets and reusable files. **Current Project** shows the current project's media. Add an image or video to the canvas to collect it with the project, or right-click a shared file and choose **Add to current project** to retain it without creating a pane. Audio files can be organized and collected. Playback of audio tracks is planned.

To reuse a project file in other sets, right-click the disk asset and choose **Save to User Library**. Older embedded images and textures remain accessible in their project. See [Project media](media.md) for backup and playback details.

## Share an instrument

Right-click a supported preset and choose **Export preset…**. Send the resulting `.symphos-preset.json` file. The recipient uses **All Presets → Import preset…**. Import adds a personal copy and resolves name conflicts with a numbered suffix. It leaves the current scene playing. The recipient decides when to load the preset.

Version 1 uses the catalog visualizer ID and its settings version. The file contains a name, note, visual settings including colors, and the saved macro bank when available. Macro targets use a relative address and are rebound to the receiving instance. MIDI controllers, project signal IDs, input devices, scene composition and collections stay local. Presets without a saved macro bank use the receiving instrument's macros.

Sharing supports installed built-in visualizers with self-contained settings. Image, Video, MilkDrop, external packages and Waterfall looks using an imported image need a separate asset or package workflow. Use a [project folder](media.md) for a complete performance. Import rejects unsupported format and settings versions, unknown visualizers and files over 512 KiB.

## Storage

The normal macOS library lives under `~/Library/Application Support/Symphos/`. Keep `presets.json` and `media-assets/` together when backing it up. Development builds use their own storage directory. Saving a project collects its retained media in the project's Assets folder. Unused shared imports remain in the User Library.
