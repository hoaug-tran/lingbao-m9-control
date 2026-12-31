# Troubleshooting

The Checks page finds most of these problems by itself. Start there and use **Copy report** if you need to open an issue.

## No mouse found

1. By cable, use one that carries data. Many charging cables do not.
2. On 2.4 GHz, set the switch under the mouse to 2.4G and click to wake it.
3. Plug the receiver straight into the PC. Hubs and front panel ports cause more trouble.
4. Unplug the receiver or the cable, wait a few seconds and plug it back in.

Bluetooth mode is not supported. The mouse still moves the cursor, but it does not accept settings that way.

## The mouse or receiver is frozen after starting Windows

Windows sometimes fails to recognize the device during startup, and Device Manager then shows an unknown USB device. Unplug it and plug it in again. Turning off USB selective suspend in the Windows power plan can help.

## Saving is blocked

Quit the maker's app, including its icon in the system tray. The app refuses to save while `LINGBAO.exe` is running, because two programs writing at once can mix up the settings.

## The settings were restored after saving

The settings read back from the mouse did not match what was sent, so the old ones were put back. Move the receiver closer or use the cable, then save again. A copy of the previous settings is in `%APPDATA%\LingBaoControl\backups`.

## The battery shows 0% while charging

The mouse does this for up to 15 minutes after you plug in the cable. If the level still does not rise after 30 minutes, take the battery out, clean the contacts and put it back, then try another cable.

## The battery drains fast

Lower the wireless polling rate to 1000 Hz and set a sleep time on the Battery page. With sleep turned off, the mouse uses power even when you are not touching it.

## One press counts as two clicks

Raise **Button delay** on the Sensor page and count again on the Checks page. If faults still show up at 10 ms, the switch is probably worn out.

## The cursor stutters

Plug the receiver into a port close to the mouse, away from USB 3 drives and Wi-Fi adapters. If the measured polling rate is far below the one you set, try a lower rate.

## Windows shows a SmartScreen warning

The installer is not code signed. Compare its hash with `SHA256SUMS.txt` in the release, then choose **More info** and **Run anyway**.

## The app closed because of an error

Open an issue and attach `%APPDATA%\LingBaoControl\crash.log`. Read it first and remove anything you do not want to share.
