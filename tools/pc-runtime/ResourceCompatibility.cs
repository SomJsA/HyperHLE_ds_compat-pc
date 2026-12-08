using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Windows.Forms;
using DeadSpaceResources;

namespace DeadSpaceBootstrap
{
    internal sealed partial class LauncherForm
    {
        private IpaProfile resourceProfile;
        private string loadedResourceIpa;
        private long resourceLength, resourceWriteTime;
        private readonly Button resourceCompatibilityInfo = new Button();
        private bool unknownCompatibilityReviewPending;
        private bool unknownCompatibilityReviewShown;

        private void BuildResourceCompatibility(Panel page)
        {
            resourceCompatibilityInfo.SetBounds(30, 755, 650, 38);
            resourceCompatibilityInfo.FlatStyle = FlatStyle.Flat;
            resourceCompatibilityInfo.Text = "IPA compatibility / IPA 适配与画质支持";
            resourceCompatibilityInfo.Click += delegate {
                try {
                    ApplyResourceCompatibility(DistributionLayout.ResolveIpa(baseDir, ipaPath.Text), false);
                    if (resourceProfile != null) MessageBox.Show(this, resourceProfile.Describe(DeadSpaceUi.UiLanguage.English), "IPA compatibility / IPA 适配", MessageBoxButtons.OK, MessageBoxIcon.Information);
                } catch (Exception error) { status.Text = error.Message; }
            };
            page.Controls.Add(resourceCompatibilityInfo);
            page.AutoScrollMinSize = new System.Drawing.Size(710, 815);
        }

        private void ApplyGameplayEnvironment(ProcessStartInfo info)
        {
            bool nativeGameplay = resourceProfile != null && resourceProfile.Adapted && nativeInputs.Checked;
            bool touchInteraction = resourceProfile != null && resourceProfile.Id != "current"
                && !nativeGameplay && (resourceProfile.Adapted || nativeInputs.Checked);
            info.EnvironmentVariables["TOUCHHLE_USER_DATA_DIR"] = SelectedDataRoot();
            info.EnvironmentVariables["TOUCHHLE_DS_NATIVE_INPUTS"] = nativeGameplay ? "1" : "0";
            foreach (string name in new[] { "TOUCHHLE_DS_EKEY_TAP", "TOUCHHLE_DS_EKEY_LEGACY" })
            {
                if (touchInteraction) info.EnvironmentVariables[name] = "1";
                else info.EnvironmentVariables.Remove(name);
            }
            bool nativeHudAllowed = nativeGameplay || (resourceProfile != null && resourceProfile.Id == "current");
            info.EnvironmentVariables["TOUCHHLE_DS_NATIVE_HUD"] = nativeHud.Checked && nativeHudAllowed ? "1" : "0";
            info.EnvironmentVariables["TOUCHHLE_DS_INPUT_MODE"] = inputMode.SelectedIndex == 1
                ? "keyboard" : inputMode.SelectedIndex == 2 ? "gamepad" : "auto";
            info.EnvironmentVariables["TOUCHHLE_DS_GAMEPAD_BINDINGS"] = ConfigurationFile("DeadSpace-Gamepad.ini");
        }

        private void ApplyResourceCompatibility(string ipa, bool reset)
        {
            var file = new FileInfo(ipa);
            bool hadSelection = loadedResourceIpa != null;
            bool changed = resourceProfile == null || !String.Equals(loadedResourceIpa, file.FullName, StringComparison.OrdinalIgnoreCase)
                || resourceLength != file.Length || resourceWriteTime != file.LastWriteTimeUtc.Ticks;
            if (changed) {
                resourceProfile = IpaProfiles.Inspect(file.FullName);
                ResetEditorLocation();
                loadedResourceIpa = file.FullName; resourceLength = file.Length; resourceWriteTime = file.LastWriteTimeUtc.Ticks;
                if (hadSelection) launchReviewCompleted = false;
                unknownCompatibilityReviewPending = resourceProfile.RequiresCompatibilityWarning;
                // Keep the saved scale when binding an existing resource at startup.
                // Switching resources still starts legacy editions in screen-matched mode.
                if ((hadSelection || reset) && resourceProfile.Id != "current")
                    SetCombo(scaleHack, AutomaticRenderScale);
            }
            if (reset) {
                advancedLighting.Checked = resourceProfile.Lighting;
                overlayEnabled.Checked = resourceProfile.HdText;
                nativeInputs.Checked = resourceProfile.Adapted || resourceProfile.Experimental;
                nativeHud.Checked = resourceProfile.Adapted;
                requestedTextLanguage = resourceProfile.HdText ? "zh-tieba" : "native";
                launchReviewCompleted = false;
            }
            advancedLighting.Enabled = resourceProfile.Lighting;
            if (!advancedLighting.Enabled) advancedLighting.Checked = false;
            overlayEnabled.Enabled = resourceProfile.HdText;
            // Known legacy profiles have their own native input layout. Keep
            // the control available so the warning dialog can let the user
            // opt into that profile instead of silently disabling it.
            nativeInputs.Enabled = resourceProfile.Id != "unknown" || resourceProfile.Experimental;
            nativeHud.Enabled = resourceProfile.Adapted;
            if (!resourceProfile.HdText) overlayEnabled.Checked = false;
            if (!nativeInputs.Enabled) nativeInputs.Checked = nativeHud.Checked = false;
            nativeHud.Checked = nativeHud.Enabled && nativeHud.Checked;
            nativeInputs.Text = resourceProfile.Experimental
                ? (DeadSpaceUi.UiLanguage.English ? "Experimental PC input compatibility (try)" : "实验性 PC 操作兼容（尝试）")
                : (DeadSpaceUi.UiLanguage.English ? "Native PC camera and movement" : "原生视角与移动");
            PopulateTextLanguages(requestedTextLanguage);
            hdTextures.Enabled = resourceProfile.Textures;
            if (!resourceProfile.Textures) hdTextures.Checked = false;
            if (saveEditorPage != null) saveEditorPage.Enabled = resourceProfile.Adapted;
            unlockChapters.Enabled = resourceProfile.Adapted && resourceProfile.Id != "world-1.0.1";
            unlockWeapons.Enabled = resourceProfile.Adapted;
            readPlugins.Enabled = resourceProfile.Id == "current";
            foreach (Control tool in profileStorageTools) tool.Enabled = resourceProfile.Id == "current";
            RefreshStoragePath();
            resourceCompatibilityInfo.Text = resourceProfile.Name + " · " + (DeadSpaceUi.UiLanguage.English ? "Compatibility / supported graphics" : "适配状态 / 支持的画质");
            UpdateTextureDescription();
        }

        private void ReviewUnknownCompatibility()
        {
            if (!unknownCompatibilityReviewPending || unknownCompatibilityReviewShown || resourceProfile == null || !resourceProfile.RequiresCompatibilityWarning) return;
            unknownCompatibilityReviewPending = false;
            unknownCompatibilityReviewShown = true;
            bool english = DeadSpaceUi.UiLanguage.English;
            DialogResult choice;
            if (resourceProfile.Id == "unknown") {
                string message = english
                    ? "This IPA fingerprint is not recognized.\r\n\r\nThe launcher will try the program HD text layer and the experimental PC input compatibility path by default. They may be incomplete for this version.\r\n\r\nChoose Yes to try them now, or No to disable both. You can change these options later and submit the IPA fingerprint to Community issues."
                    : "这个 IPA 指纹尚未识别。\r\n\r\n启动器默认尝试程序内置高清文字组件和实验性 PC 操作兼容路径；该版本可能存在不完整行为。\r\n\r\n选择“是”立即尝试，选择“否”关闭这两项。之后仍可在启动器修改，并携带 IPA 指纹到 Community 提 issue。";
                string title = english ? "Unrecognized IPA / Experimental compatibility" : "未识别 IPA / 实验性兼容";
                choice = MessageBox.Show(this, message, title, MessageBoxButtons.YesNo,
                    MessageBoxIcon.Warning, MessageBoxDefaultButton.Button1);
            } else {
                using (var icon = SystemIcons.Warning.ToBitmap())
                using (var warning = new LegacyIpaReviewForm(english, icon))
                    choice = warning.ShowDialog(this);
            }
            bool enabled = choice == DialogResult.Yes;
            overlayEnabled.Checked = enabled;
            nativeInputs.Checked = enabled;
            if (!enabled) requestedTextLanguage = "native";
            PopulateTextLanguages(requestedTextLanguage);
        }

        private string SelectedTextLanguageId()
        {
            if (resourceProfile == null || hdTextLanguage.SelectedIndex < 0 || hdTextLanguage.SelectedIndex >= resourceProfile.Languages.Count)
                return requestedTextLanguage ?? "native";
            return resourceProfile.Languages[hdTextLanguage.SelectedIndex].Id;
        }

        private DeadSpaceResources.IpaLanguage SelectedTextLanguage()
        {
            if (resourceProfile == null) return null;
            return DeadSpaceResources.IpaProfiles.FindLanguage(resourceProfile, SelectedTextLanguageId());
        }

        private DeadSpaceResources.IpaLanguage EffectiveTextLanguage()
        {
            if (resourceProfile == null) return null;
            return DeadSpaceResources.IpaProfiles.EffectiveLanguage(resourceProfile, SelectedTextLanguageId());
        }

        private DeadSpaceResources.IpaLanguage SelectedLaunchTextLanguage()
        {
            // Keep the selected bank. The native VFS merges missing Japanese
            // entries from English at launch; disabling the component remains
            // a fully native path.
            return SelectedTextLanguage();
        }

        private bool PrepareNativeLanguageSetting(DeadSpaceResources.IpaLanguage language)
        {
            if (!overlayEnabled.Checked || language == null || resourceProfile == null || resourceProfile.BundleIdentifier == null) return true;
            string profilePath = SaveStorage.ProfilePath(SelectedDataRoot(), resourceProfile.BundleIdentifier);
            string file = Path.Combine(profilePath, "Documents", "var", "settings.sb");
            if (!File.Exists(file)) return true;
            try
            {
                var document = new SaveDocument(file);
                SaveValue current;
                if (!document.Values.TryGetValue("language", out current))
                {
                    status.Text = "已有 settings.sb，但缺少语言字段；已保留原存档，未启动。";
                    return false;
                }
                if (String.Equals(current.Value, language.Directory, StringComparison.Ordinal)) return true;
                string backup = document.Write(new Dictionary<string, string> { { "language", language.Directory } });
                status.Text = "已将 settings.sb 语言切换为 " + language.Directory + "；原文件备份于 " + backup;
                return true;
            }
            catch (Exception error)
            {
                status.Text = "无法安全切换 settings.sb 语言，已保留原存档：" + error.Message;
                return false;
            }
        }

        private void PopulateTextLanguages(string preferred)
        {
            hdTextLanguage.Items.Clear();
            hdTextLanguage.SelectedIndex = -1;
            if (resourceProfile != null && resourceProfile.HdText)
            {
                foreach (DeadSpaceResources.IpaLanguage language in resourceProfile.Languages)
                    hdTextLanguage.Items.Add(language.Display(DeadSpaceUi.UiLanguage.English));
                int selected = -1;
                for (int i = 0; i < resourceProfile.Languages.Count; i++)
                    if (String.Equals(resourceProfile.Languages[i].Id, preferred, StringComparison.OrdinalIgnoreCase)) { selected = i; break; }
                if (selected < 0) for (int i = 0; i < resourceProfile.Languages.Count; i++)
                    if (resourceProfile.Languages[i].HdOverlay) { selected = i; break; }
                if (selected >= 0) { hdTextLanguage.SelectedIndex = selected; requestedTextLanguage = resourceProfile.Languages[selected].Id; }
            }
            if (resourceProfile == null || !resourceProfile.HdText) requestedTextLanguage = "native";
            ApplyResourceResolutionOptions();
            UpdateTextLanguageVisibility();
        }

        private void UpdateTextLanguageVisibility()
        {
            bool visible = resourceProfile != null && resourceProfile.HdText && overlayEnabled.Enabled && overlayEnabled.Checked && hdTextLanguage.Items.Count > 0;
            hdTextLanguage.Visible = hdTextLanguageLabel.Visible = visible;
            hdTextLanguage.Enabled = visible;
        }
    }

    internal sealed class LegacyIpaReviewForm : Form
    {
        internal LegacyIpaReviewForm(bool english, Image warningIcon)
        {
            Text = english ? "Legacy IPA / Verification notice" : "旧 IPA / 验收提示";
            Font = SystemFonts.MessageBoxFont;
            AutoScaleMode = AutoScaleMode.Dpi;
            AutoSize = true;
            AutoSizeMode = AutoSizeMode.GrowAndShrink;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            StartPosition = FormStartPosition.CenterParent;
            ShowInTaskbar = false;
            MinimizeBox = false;
            MaximizeBox = false;

            var body = new TableLayoutPanel {
                AutoSize = true, Dock = DockStyle.Fill, ColumnCount = 2,
                Padding = new Padding(22, 18, 22, 18), Margin = Padding.Empty,
                BackColor = SystemColors.Window, ForeColor = SystemColors.WindowText
            };
            body.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 48));
            body.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
            body.Controls.Add(new PictureBox {
                Image = warningIcon, Size = new Size(36, 36), SizeMode = PictureBoxSizeMode.CenterImage,
                Margin = Padding.Empty
            }, 0, 0);
            body.Controls.Add(new Label {
                AutoSize = true, MaximumSize = new Size(455, 0), Margin = Padding.Empty, UseMnemonic = false,
                Text = english
                    ? "This recognized legacy IPA is still awaiting a full playthrough test.\r\n\r\nYou can enable the matching compatibility profile and the built-in HD text component. Hold Alt in game to temporarily use the mouse for single clicks.\r\n\r\nYou can change these options in the launcher and include the IPA fingerprint when reporting an issue to the community."
                    : "这个已识别的旧 IPA 尚未完成游戏内全流程验收。\r\n\r\n可以启用对应的兼容配置和程序内置高清文字组件。游戏内按住 Alt，可以临时激活鼠标单点操作。\r\n\r\n之后仍可在启动器修改这些选项。向社区反馈时可附上 IPA 指纹。"
            }, 1, 0);

            var enable = new Button {
                Text = english ? "Accept and enable" : "已知并启用",
                AutoSize = true, Padding = new Padding(10, 3, 10, 3), DialogResult = DialogResult.Yes
            };
            var disable = new Button {
                Text = english ? "Disable compatibility" : "关闭兼容路径",
                AutoSize = true, Padding = new Padding(10, 3, 10, 3), DialogResult = DialogResult.No
            };
            var buttons = new FlowLayoutPanel {
                AutoSize = true, Dock = DockStyle.Fill, FlowDirection = FlowDirection.RightToLeft,
                WrapContents = false, Padding = new Padding(12, 7, 15, 7), Margin = Padding.Empty
            };
            buttons.Controls.Add(disable);
            buttons.Controls.Add(enable);

            var layout = new TableLayoutPanel { AutoSize = true, Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 2 };
            layout.Controls.Add(body, 0, 0);
            layout.Controls.Add(buttons, 0, 1);
            Controls.Add(layout);
            AcceptButton = enable;
            CancelButton = disable;
            ActiveControl = enable;
        }
    }
}
