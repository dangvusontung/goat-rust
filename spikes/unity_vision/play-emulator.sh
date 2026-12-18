#!/usr/bin/env bash
# Run the x86_64 build on a dedicated virtual device, never on an attached phone.
set -eu
cd "$(dirname "$0")"
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
adb="$sdk/platform-tools/adb"
emulator="$sdk/emulator/emulator"
avd=${GOAT_AVD:-GOAT_API_36}
apk=Build/Vision-x86_64.apk
if [[ ! -s $apk ]]; then echo "Build with bash run.sh Emulator first" >&2; exit 1; fi
if ! "$emulator" -list-avds | grep -Fxq "$avd"; then
  echo "Create the x86_64 AVD $avd first. See README.md." >&2
  exit 1
fi
find_goat_avd(){
  local device
  for device in $("$adb" devices | awk '/^emulator-[0-9]+[[:space:]]+device/{print $1}'); do
    if "$adb" -s "$device" emu avd name | tr -d '\r' | grep -Fxq "$avd"; then
      echo "$device"
      return 0
    fi
  done
  return 1
}
serial=$(find_goat_avd || true)
if [[ -z $serial ]]; then
  nohup "$emulator" -avd "$avd" -gpu "${GOAT_GPU:-host}" -no-snapshot -no-boot-anim >Build/emulator-device.log 2>&1 </dev/null &
  pid=$!
  for ((i=0;i<100;i++));do
    sleep 2
    serial=$(find_goat_avd || true)
    if [[ -n $serial ]];then break;fi
    if ! kill -0 "$pid" 2>/dev/null;then tail -20 Build/emulator-device.log;exit 1;fi
  done
fi
if [[ -z $serial ]];then echo "Timed out waiting for $avd" >&2;exit 1;fi
device_adb(){ "$adb" -s "$serial" "$@"; }
for ((i=0;i<100;i++));do
  if [[ $(device_adb shell getprop sys.boot_completed | tr -d '\r') == 1 ]];then break;fi
  sleep 2
done
if ((i==100));then echo "Android did not finish booting" >&2;exit 1;fi
device_adb install -r "$apk"
device_adb shell am start -W -n com.goatlab.unityvision/com.unity3d.player.UnityPlayerGameActivity
echo "Running GOAT on $serial ($avd)"
