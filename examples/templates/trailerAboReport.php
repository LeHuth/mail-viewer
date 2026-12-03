<?php
/* @var $theatre string */
/* @var $trailerDownloads array */
?>
<tr>
    <td class="innerlargepadding borderbottom" style="padding-top:30px;padding-bottom:30px;padding-right:20px;padding-left:20px;border-bottom-width:1px;border-bottom-style:solid;border-bottom-color:#000;" >
        <table width="100%" border="0" cellspacing="0" cellpadding="0">
            <tr>
                <td class="h1" colspan="2" style="color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-family:sans-serif;font-size:25px;line-height:28px;font-weight:bold;padding-top:0;padding-bottom:30px;padding-right:0;padding-left:0;" >
                    <?php echo Yii::t('delivery', 'SHARC Trailer-Abo-Report'); ?>
                </td>
            </tr>
            <tr>
                <td class="h2" colspan="2" style="color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-family:sans-serif;padding-top:0;padding-bottom:15px;padding-right:0;padding-left:0;font-size:15px;line-height:28px;font-weight:bold;" >
                    Olá <?php echo CHtml::encode(trim($theatre)); ?>,
                </td>
            </tr>
            <tr>
                <td class="bodycopy bottom20padding" colspan="2" style="padding-bottom:20px;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:15px;line-height:20px;font-family:sans-serif;" >
                    Abaixo você encontra a lista de todos os trailers baixados com sucesso.
                </td>
            </tr>
            <tr>
                <td class="bodycopy bottom20padding" colspan="2" style="padding-bottom:20px;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:15px;line-height:20px;font-family:sans-serif;" >
                    Se houver alguma dúvida ou se precisarem de mais informações, por favor entrem  em contato com
                    <a href="mailto:<?php echo SHARC_SUPPORT_EMAIL; ?>" target="_blank" rel="noreferrer" style="color:<?php echo ThemeStyle::get('email','contentLinkColor'); ?>;text-decoration:none;font-family:sans-serif;" ><font color="<?php echo ThemeStyle::get('email','contentLinkColor'); ?>"><?php echo SHARC_SUPPORT_EMAIL; ?></font></a>
                     -  Whatsapp:+55 11 99268-5545<br /><br /><br />
                    Atenciosamente,<br />
                    <br />
                    <?php if (isset(Yii::app()->params['mail']['footer']) && is_array(Yii::app()->params['mail']['footer']) ): ?>
                        <?php foreach ( Yii::app()->params['mail']['footer'] as $footerRow ): ?>
                            <?php echo $footerRow; ?><br>
                        <?php endforeach; ?>
                    <?php else: ?>
                        Equipe Labo
                    <?php endif; ?>
                </td>
            </tr>
        </table>
    </td>
</tr>
<tr>
    <td class="innerlargepadding" style="padding-top:30px;padding-bottom:30px;padding-right:20px;padding-left:20px;" >
        <table width="100%" border="0" cellspacing="0" cellpadding="0">
            <tr>
                <td class="h3" style="color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-family:sans-serif;padding-top:0;padding-bottom:0;padding-right:0;padding-left:0;font-size:16px;line-height:22px;font-weight:bold;" >
                    <?php echo Yii::t('delivery', 'Informations'); ?>
                </td>
            </tr>
            <tr>
                <td class="bottom5padding" style="padding-bottom:5px;" >&nbsp;</td>
            </tr>
            <?php foreach($trailerDownloads as $trailerDownload) : ?>
            <?php
                // Push trailers behavior differently than Feature / Trailer
                $isPush = ((int) $trailerDownload->dcpfile_type === Trailer::TYPE_AUTO_TRAILER);

                if ($isPush) {
                    // Prefer the trailer_download log ident snapshot. Fall back to the
                    // trailer version
                    $logEntry = TrailerDownloadLogEntry::model()->findByAttributes(
                        array('mcu_download_id' => $trailerDownload->download_id)
                    );
                    if ($logEntry !== null) {
                        $displayTitle = trim(preg_replace('/^[^:]*:\s*/', '', (string) $logEntry->ident));
                    } elseif (!empty($trailerDownload->trailerVersion)) {
                        $pushTrailer = $trailerDownload->trailerVersion->trailer;
                        $displayTitle = trim(($pushTrailer->filmtitels[0]->Name ?? $pushTrailer->name) . ' ' . $pushTrailer->getTrailerName());
                    } else {
                        $displayTitle = '';
                    }
                } else {
                    // Normal trailer needs the live version; skip the row if it is gone.
                    if (empty($trailerDownload->trailerVersion)) { continue; }
                    $trailerVersion = $trailerDownload->trailerVersion;
                    $trailer = $trailerVersion->trailer;
                    $displayTitle = trim(($trailer->filmtitels[0]->Name ?? $trailer->name) . ' ' . $trailer->getTrailerName());
                }

                if ($displayTitle === '') { continue; }
                $finished = (new DateTime($trailerDownload->finished_day))->format('d.m.Y');
            ?>
            <tr>
                <td class="bodycopy" style="color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:15px;line-height:20px;font-family:sans-serif;" >
                    <!--[if (gte mso 9)|(IE)]>
                      <table width="480" align="left" cellpadding="0" cellspacing="0" border="0">
                        <tr>
                          <td>
                    <![endif]-->
                    <table class="col480" align="left" border="0" cellpadding="0" cellspacing="0" style="width:100%;max-width:480px;" >
                        <tr>
                            <td class="bottom5padding" colspan="2" style="padding-bottom:5px;" >&nbsp;</td>
                        </tr>
                        <tr>
                            <td class="h4" colspan="2" style="color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-family:sans-serif;padding-top:0;padding-bottom:15px;padding-right:0;padding-left:0;font-size:14px;line-height:19px;" ><strong><?php echo CHtml::encode($displayTitle); ?></strong></td>
                        </tr>
                        <?php if (!$isPush) : ?>
                        <tr>
                            <td valign="top" class="stext" style="vertical-align: top;width:200px;white-space:nowrap;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:14px;line-height:19px;font-family:sans-serif;" ><?php echo Yii::t('delivery', 'Details'); ?>:&nbsp;</td>
                            <td valign="top" class="stext" style="vertical-align: top;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:14px;line-height:19px;font-family:sans-serif;" ><?php echo CHtml::encode($trailerVersion->getFileDescription()); ?></td>
                        </tr>
                        <tr>
                            <td valign="top" class="stext" style="vertical-align: top;width:200px;white-space:nowrap;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:14px;line-height:19px;font-family:sans-serif;" ><?php echo Yii::t('delivery', 'Running Time'); ?>:&nbsp;</td>
                            <td valign="top" class="stext" style="vertical-align: top;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:14px;line-height:19px;font-family:sans-serif;" ><?php echo  $trailer->duration_m . ':' . $trailer->duration_s . ' min'; ?></td>
                        </tr>
                        <?php endif; ?>
                        <tr>
                            <td valign="top" class="stext" style="vertical-align: top;width:200px;white-space:nowrap;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:14px;line-height:19px;font-family:sans-serif;" ><?php echo Yii::t('delivery', 'Download finished on'); ?>:&nbsp;</td>
                            <td valign="top" class="stext" style="vertical-align: top;color:<?php echo ThemeStyle::get('email','contentFontColor'); ?>;font-size:14px;line-height:19px;font-family:sans-serif;" ><?php echo $finished;?></td>
                        </tr>
                        <tr>
                            <td class="bottompad" colspan="2">&nbsp;</td>
                        </tr>
                    </table>
                    <!--[if (gte mso 9)|(IE)]>
                          </td>
                        </tr>
                    </table>
                    <![endif]-->
                </td>
            </tr>
            <?php endforeach; ?>
        </table>
    </td>
</tr>
