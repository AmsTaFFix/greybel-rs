;;; greybel.el --- greybel-lsp for Emacs 29 or later with Eglot -*- lexical-binding: t -*-

;;; Commentary:

;; Load from init.el: (load "/path/to/greybel.el")

;;; Code:

(require 'eglot)
(require 'project)

(define-derived-mode greyscript-mode prog-mode "GreyScript"
  "Major mode for GreyScript files."
  (setq-local comment-start "// ")
  (setq-local comment-start-skip "//+\\s-*"))

(add-to-list 'auto-mode-alist '("\\.src\\'" . greyscript-mode))

(add-to-list 'eglot-server-programs
             '(greyscript-mode . ("greybel-lsp" "--stdio"
                                  :initializationOptions (:dialect "greyscript"))))

(add-to-list 'project-vc-extra-root-markers "greybel.json")

;; The `greybel` settings section; write false as :json-false, for example
;; (setq-default eglot-workspace-configuration
;;               '(:greybel (:features (:formatting :json-false))))

(add-hook 'greyscript-mode-hook #'eglot-ensure)

(provide 'greybel)
;;; greybel.el ends here
