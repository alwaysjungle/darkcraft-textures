# Upload the 79 plate map crops to Higgsfield

Upload these 79 images to Higgsfield and record their media ids. This is mechanical work.

1. Call ToolSearch with `select:mcp__Higgsfield__media_upload,mcp__Higgsfield__media_confirm`.
2. Get the file names with `ls /home/user/darkcraft-textures/DarkCraft/area1/plates/maps/*.png`. There are 79 files, named `01.png` to `79.png`; one number is skipped.
3. Take the files in groups of up to 20. For each group:
   - Call `mcp__Higgsfield__media_upload` with `files` set to a list of `{"filename": "<NN>.png", "content_type": "image/png"}`.
   - PUT each file to its `upload_url` with curl, using the `/home/user/darkcraft-textures/DarkCraft/area1/plates/maps/<NN>.png` path and the method and headers the result gives. Check that every PUT returns HTTP 200.
   - Call `mcp__Higgsfield__media_confirm` with `type` "image" and `media_ids` set to that group's ids.
4. Write `/home/user/darkcraft-textures/DarkCraft/area1/plates/maps/ids.json` as `{"01": "<media id>", "02": ..., ...}`. Key each id by the file's number, using exactly the id that media_upload returned for that filename.
5. Check that the file parses and has 79 keys.

Budget: 40 tool calls. Reply with one line: `maps uploaded: <n> of 79`.
