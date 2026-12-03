<?php
// Stand-in for the SHARC mail layout, rebuilt from a rendered trailer mail.
// It is not the real layout: set "layout" in the settings to a copy of the
// real one to see its head styles and media queries.
/* @var $content string */
$base = Yii::app()->baseUrl;
?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" lang="<?php echo CHtml::encode(Yii::app()->language); ?>">
    <head>
        <meta http-equiv="Content-Type" content="text/html; charset=utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1.0" />
        <title>SHARC Trailer Portal</title>
    </head>
    <body style="margin:0;padding:0;min-width:100%!important;color:#FFFFFF;font-family:sans-serif;font-size:15px;line-height:20px;">
        <table width="100%" border="0" cellpadding="0" cellspacing="0">
            <tr>
                <td>
                    <table class="content" align="center" cellpadding="0" cellspacing="0" border="0" bgcolor="#0090D7" style="width:100%;max-width:600px;">
                        <tr>
                            <td class="header" style="padding:14px 20px;">
                                <a href="<?php echo $base; ?>/" target="_blank" rel="noreferrer">
                                    <img class="fix" src="<?php echo $base; ?>/images/email/SHARC_download_header.png" width="560" height="68" border="0" alt="SHARC" style="display:block;height:auto;width:100%;max-width:560px;max-height:68px;" />
                                </a>
                            </td>
                        </tr>
                    </table>
                </td>
            </tr>
            <tr>
                <td>
                    <table class="content" align="center" cellpadding="0" cellspacing="0" border="0" bgcolor="#1b1b1b" style="width:100%;max-width:600px;">
                        <?php echo $content; ?>
                    </table>
                </td>
            </tr>
            <tr>
                <td>
                    <table class="content" align="center" cellpadding="0" cellspacing="0" border="0" bgcolor="#1b1b1b" style="width:100%;max-width:600px;">
                        <tr>
                            <td width="50%" valign="top" align="left"></td>
                            <td width="50%" valign="top" align="right">
                                <img class="fix" src="<?php echo $base; ?>/images/email/SHARC_top.png" width="90" height="26" border="0" alt="" style="display:block;height:auto;width:45%;max-width:90px;" />
                            </td>
                        </tr>
                        <tr>
                            <td width="50%" bgcolor="#0090D7" valign="top" align="left" style="padding:0 0 0 20px;color:#adadad;font-family:sans-serif;">
                                <a href="<?php echo $base; ?>/" target="_blank" rel="noreferrer">
                                    <img class="fix" src="<?php echo $base; ?>/images/email/SHARC_download.png" width="71" height="40" border="0" alt="SHARC" style="display:block;height:auto;width:100%;max-width:71px;" />
                                </a>
                            </td>
                            <td width="50%" bgcolor="#0090D7" valign="top" align="right" style="color:#adadad;font-family:sans-serif;">
                                <img class="fix" src="<?php echo $base; ?>/images/email/SHARC_bottom.png" width="90" height="24" border="0" alt="" style="display:block;height:auto;width:45%;max-width:90px;" />
                            </td>
                        </tr>
                    </table>
                </td>
            </tr>
        </table>
    </body>
</html>
