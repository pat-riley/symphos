# Symphos Browser

Open or close the browser with the top-left sidebar icon or **Cmd/Ctrl+B**. Use **Cmd/Ctrl+P** to toggle Properties. Press **⌘F** on macOS or **Ctrl+F** elsewhere to focus search. Search filters the current section by name and includes preset notes. Changing sections clears the filter.

Use **↑ ↓** to move through sections or results. **→** enters a section, expands a group or moves to its first child. **←** collapses a group or goes back one level. Use **Home** and **End** to jump to the first or last item. From search, press **↓** to browse matches. Press **Enter** on a result to load it or **Escape** to return to the section list.

Click a pane and press **Delete** or **Backspace** to close it. The instrument stays in Scenes and Mixer. Click its track header to restore the pane. To remove the instrument, select its track header in Scenes and press **Delete**. Closing a mirrored view or Master preview leaves the original channel intact.

## Play an instrument

- In **Visualizers**, click an instrument to expand its presets. Double-click the instrument itself to add its starting look.
- Double-click a preset to create an independent pane, even if another pane already uses that visualizer. Drag to an edge to split or onto a pane's center to replace it.
- Select a pane and click the disk in the browser to save a named preset with an optional note. Each save creates another entry. **All Presets** lists factory and saved presets by instrument.
- The browser arrows audition presets on the selected pane. Click the name between the arrows and the disk to find the instrument in the list. Right-click a preset to replace the selected pane, export a copy or manage a personal save.
- **Gradients** opens the palette and swatch editor. **Mixer** handles layer order, blending and transforms. In **Scenes**, drop into open space to add a track and its linked pane. Drop a matching preset onto a slot to save a variation. A different visualizer replaces the whole column. Undo restores the previous clips.

## Organize a set

Drag an instrument, preset, image or video onto a collection. You can also right-click a row or press **1–7** to toggle its colors. An item can belong to multiple collections. Inside a collection, click the **×** on a row or press **Delete** to remove just that membership.

Use **Edit** next to Collections to rename, delete or recreate a collection. Double-click a collection name to rename it directly. **F2** or **⌘R** (**Ctrl+R** elsewhere) renames the selected collection or personal preset. Deleting a collection keeps its contents in their original locations. Red starts with your existing favorites. Collections and their labels are local to this installation.

**Media** combines project assets and shared files. Use **Import media…** to copy an image, movie or audio file to the shared library. **User Library** lists your saved presets and reusable files. **Current Project** shows the current project's media. Add an image or video to the canvas to collect it with the project, or right-click a shared file and choose **Add to current project** to retain it without creating a pane. Audio files can be organized and collected. Playback of audio tracks is planned.

To reuse a project file in other sets, right-click the disk asset and choose **Save to User Library**. Older embedded images and textures remain accessible in their project. See [Project media](media.md) for backup and playback details.

## Share an instrument

Right-click a supported preset and choose **Export preset…**. Send the resulting `.symphos-preset.json` file. The recipient uses **All Presets → Import preset…**. Import adds a personal copy and resolves name conflicts with a numbered suffix. It leaves the current scene playing. The recipient decides when to load the preset.

Version 1 uses the catalog visualizer ID and its settings version. The file contains a name, note, visual settings including colors, and the saved macro bank when available. Macro targets use a relative address and are rebound to the receiving instance. MIDI controllers, project signal IDs, input devices, scene composition and collections stay local. Presets without a saved macro bank use the receiving instrument's macros.

Sharing supports installed built-in visualizers with self-contained settings. Image, Video, MilkDrop, external packages and Waterfall looks using an imported image need a separate asset or package workflow. Use a [project folder](media.md) for a complete performance. Import rejects unsupported format and settings versions, unknown visualizers and files over 512 KiB.

## Storage

The normal macOS library lives under `~/Library/Application Support/Symphos/`. Keep `presets.json` and `media-assets/` together when backing it up. Development builds use their own storage directory. Saving a project collects its retained media in the project's Assets folder. Unused shared imports remain in the User Library.
