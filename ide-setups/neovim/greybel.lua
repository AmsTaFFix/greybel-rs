-- greybel-lsp for Neovim 0.10 or later. Copy to ~/.config/nvim/after/plugin/greybel.lua.

vim.filetype.add({ extension = { src = 'greyscript' } })

local config = {
  cmd = { 'greybel-lsp', '--stdio' },
  init_options = { dialect = 'greyscript' },
  -- The `greybel` settings section, for example { greybel = { features = { formatting = false } } }.
  settings = {},
}

if vim.fn.has('nvim-0.11') == 1 then
  vim.lsp.config('greybel', vim.tbl_extend('force', config, {
    filetypes = { 'greyscript' },
    root_markers = { 'greybel.json', '.git' },
  }))
  vim.lsp.enable('greybel')
else
  vim.api.nvim_create_autocmd('FileType', {
    pattern = 'greyscript',
    callback = function(args)
      vim.lsp.start(vim.tbl_extend('force', config, {
        name = 'greybel',
        root_dir = vim.fs.root(args.buf, { 'greybel.json', '.git' })
          or vim.fs.dirname(vim.api.nvim_buf_get_name(args.buf)),
      }))
    end,
  })
end
