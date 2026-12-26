# Installs Marble on Windows, opens it and clicks around like a person would. Used by the Windows workflow.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System.Runtime.InteropServices;
public static class Mouse {
	[DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
	[DllImport("user32.dll")] static extern void mouse_event(uint what, uint x, uint y, uint data, int extra);
	public static void Click(int x, int y) {
		SetCursorPos(x, y);
		System.Threading.Thread.Sleep(200);
		mouse_event(2, 0, 0, 0, 0);
		mouse_event(4, 0, 0, 0, 0);
	}
}
"@
$ui = [System.Windows.Automation.AutomationElement]
$out = New-Item -ItemType Directory -Force "windows-check"

function Save-Screen($name) {
	$area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
	$image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
	[System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
	$image.Save((Join-Path $out.FullName "$name.png"))
}

# Waits for something on screen with exactly this name.
function Find-Named($name, $scope = "Descendants", $from = $ui::RootElement, $seconds = 40) {
	$named = New-Object System.Windows.Automation.PropertyCondition $ui::NameProperty, $name
	for ($i = 0; $i -lt $seconds; $i++) {
		$found = $from.FindFirst($scope, $named)
		if ($found) { return $found }
		Start-Sleep 1
	}
	Save-Screen "failed"
	throw "Couldn't find '$name' on screen."
}

function Click-Named($name) {
	$box = (Find-Named $name "Descendants" (Find-Named "Marble" "Children")).Current.BoundingRectangle
	[Mouse]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2)
}

$installer = Get-ChildItem "src-tauri/target/release/bundle/nsis/*.exe" | Select-Object -First 1
Start-Process $installer.FullName "/S" -Wait
$app = Start-Process "$env:LOCALAPPDATA\Marble\ssc.exe" -PassThru

$null = Find-Named "Recently played"
# The test machine's screen is small, and the taskbar would cover the player.
$main = Find-Named "Marble" "Children"
$main.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState("Maximized")
Start-Sleep 2
Save-Screen "home"
Write-Host "Home opened."

Click-Named "Sign in"
$login = Find-Named "Spotify sign in" "Children"
Start-Sleep 8
Save-Screen "sign-in"
$app.Refresh()
if ($app.HasExited -or -not $app.Responding) { throw "Marble froze while signing in." }
Write-Host "The sign-in window opened."
$login.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
Start-Sleep 2

Click-Named "Profile and settings"
Click-Named "Marble settings"
$null = Find-Named "Screen saver"
Save-Screen "settings"
Write-Host "Settings opened."

# The label next to a switch has the same name, so look for the one you can press.
$both = New-Object System.Windows.Automation.AndCondition @(
	(New-Object System.Windows.Automation.PropertyCondition $ui::NameProperty, "Taskbar icon"),
	(New-Object System.Windows.Automation.PropertyCondition $ui::IsKeyboardFocusableProperty, $true)
)
$switch = $main.FindFirst("Descendants", $both)
if (-not $switch) { throw "Couldn't find the taskbar icon switch." }
$switch.SetFocus()
Start-Sleep 1
$box = $switch.Current.BoundingRectangle
[Mouse]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2)
Start-Sleep 2

Click-Named "More"
Click-Named "Open lyrics window"
$lyrics = Find-Named "Marble lyrics" "Children"
$null = Find-Named "Play a song in Marble to see it here." "Descendants" $lyrics
Start-Sleep 2
Save-Screen "lyrics-window"
$app.Refresh()
if ($app.HasExited -or -not $app.Responding) { throw "Marble stopped working." }
Write-Host "The lyrics window opened."

# Closing Marble closes everything, even with the lyrics window and the taskbar icon there.
$main.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
if (-not $app.WaitForExit(15000)) {
	Save-Screen "failed"
	throw "Marble was still running after its window closed."
}
Write-Host "Everything worked."
