# Example Yoink Plugin (`echo`)

This directory is a minimal external plugin implementing Yoink's JSON-RPC 2.0
protocol.

## Try it locally

1. Copy `plugin.toml.example` to `plugin.toml` inside a local folder outside the
   repository (or edit a local copy) and set `command` to the absolute path of
   your Python executable.
2. Register the plugin directory (Yoink only records the path and never runs
   install scripts):

   ```sh
   yoink plugin install /absolute/path/to/echo
   yoink plugin list --json
   yoink plugin info echo
   yoink plugin resolve https://example.org/demo
   ```

3. Test inspection and download:

   ```sh
   yoink https://example.org/demo --info --json
   yoink https://example.org/demo -o downloads --json
   ```

4. Unregister the plugin without deleting your files:

   ```sh
   yoink plugin remove echo
   ```
